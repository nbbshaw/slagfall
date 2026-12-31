#!/usr/bin/env python3
"""Turn a finished recording into a music file for the game.

It sets the loudness, and makes a loop by fading the end of the track into its start. To keep the
beat, it cuts the loop where the end sounds most like the start.

Run: python3 art-source/audio/prepare_track.py <recording> <name> <LUFS> [--start <seconds>] [--end <seconds>] [--loop [<seconds>]] [--lead <seconds>]
For example: prepare_track.py calm_1_3.wav calm_1 -20 --end 185
Needs numpy, and ffmpeg with libvorbis.
"""

import argparse
import re
import subprocess
from pathlib import Path

import numpy as np

RATE = 44100
OUT = Path(__file__).resolve().parents[2] / "game" / "audio" / "music"
FADE = 4  # Seconds that the end and the start share.
SEARCH = 6  # Seconds before the end in which the loop may be cut.
HOP = 441  # Samples between two measurements of the loudness.


def read(path: str) -> np.ndarray:
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-ac", "2", "-ar", str(RATE), "-f", "f32le", "-"],
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, "<f4").reshape(-1, 2).astype(float)


def hits(sides: np.ndarray) -> np.ndarray:
    """How sharply the sound rises, every hundredth of a second. Beats stand out in it."""
    mono = sides.mean(axis=1)
    frames = mono[: len(mono) // HOP * HOP].reshape(-1, HOP)
    rise = np.maximum(np.diff(np.log(np.sqrt(np.mean(frames**2, axis=1)) + 1e-4)), 0)
    return rise - rise.mean()


def loop(sides: np.ndarray, length: float) -> np.ndarray:
    """A length of 0 looks for the best place to cut."""
    fade = FADE * RATE
    assert len(sides) > 4 * fade, "The recording is too short to loop."
    start = hits(sides[:fade])
    end = hits(sides[-(FADE + SEARCH) * RATE:])
    cuts = [np.dot(start, end[at: at + len(start)]) for at in range(len(end) - len(start) + 1)]
    cut = len(sides) - (FADE + SEARCH) * RATE + int(np.argmax(cuts)) * HOP
    if length:
        cut = round(length * RATE)
        assert cut + fade <= len(sides), f"The recording must go on for {FADE} s after the loop."
    curve = np.linspace(0, np.pi / 2, fade)[:, None]
    out = sides[:cut].copy()
    out[:fade] = out[:fade] * np.sin(curve) + sides[cut: cut + fade] * np.cos(curve)
    return out


def loudness(sides: np.ndarray) -> float:
    report = subprocess.run(["ffmpeg", "-hide_banner", "-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", "-",
                             "-af", "ebur128", "-f", "null", "-"],
                            input=sides.astype("<f4").tobytes(), capture_output=True, check=True).stderr.decode()
    return float(re.findall(r"I:\s+(-?[\d.]+) LUFS", report)[-1])


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("recording")
    parser.add_argument("name")
    parser.add_argument("lufs", type=float)
    parser.add_argument("--start", type=float, default=0, help="leave out everything before this second")
    parser.add_argument("--end", type=float, help="leave out everything after this second")
    parser.add_argument("--loop", type=float, nargs="?", const=0,
                        help="make a loop, of this many seconds if given. Whole bars sound best")
    parser.add_argument("--lead", type=float, default=0, help="add this much silence, for a sound that plays first")
    options = parser.parse_args()

    sides = read(options.recording)
    sides = sides[int(options.start * RATE): int(options.end * RATE) if options.end else None]
    if options.loop is not None:
        sides = loop(sides, options.loop)
    sides *= 10 ** ((options.lufs - loudness(sides)) / 20)
    peak = np.max(np.abs(sides))
    if peak > 0.89:
        # Rounds off the peaks above half of full scale, and leaves the rest alone.
        over = np.abs(sides) > 0.5
        sides[over] = np.sign(sides[over]) * (0.5 + 0.39 * np.tanh((np.abs(sides[over]) - 0.5) / 0.39))
    sides = np.concatenate([np.zeros((int(options.lead * RATE), 2)), sides])
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", "-",
                    "-c:a", "libvorbis", "-q:a", "3", "-map_metadata", "-1", "-fflags", "+bitexact",
                    "-flags:a", "+bitexact", str(OUT / f"{options.name}.ogg")],
                   input=sides.astype("<f4").tobytes(), check=True)
    print(f"{options.name}: {len(sides) / RATE:.1f} s, {loudness(sides):.1f} LUFS, peak before rounding {peak:.2f}")


if __name__ == "__main__":
    main()
