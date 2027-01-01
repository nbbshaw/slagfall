#!/usr/bin/env python3
"""Turn generated recordings of places into loops for game/audio/places/.

It removes the rumble, fades the end of a recording into its start, and sets the level of the
loops that make_places.py makes for the same place. The recordings are too big for this
repository. How each one was generated is in art-source/audio/records/.

Run: python3 art-source/audio/prepare_places.py <folder with the recordings> [--out <folder>] [name ...]
Needs numpy, and ffmpeg with libvorbis.
"""

import argparse
import subprocess
from pathlib import Path

import numpy as np

from make_places import LOOPS, MOST_HISS, OUT, RATE, average, hiss, write
from synth import band

# For each loop: its recording, the seconds to use, how long the end and the start overlap, and the speed.
RECORDINGS = {
    "wind_open_7": ("wind_open_8.wav", 1, 57, 4, 1),
    # Slowed down, because its notes were as high as the slag horn and could be taken for it.
    "fog_1": ("fog_c.wav", 0, 47.5, 0.5, 0.6),
    "fog_2": ("fog_c.wav", 0, 50.8, 0.5, 0.56),
    "enemy_march_1": ("enemy_march_1.wav", 0, 9, 0.5, 1),
    "enemy_march_2": ("enemy_march_2.wav", 0, 9.5, 0.5, 1),
    "truck_drive_1": ("truck_drive_1.wav", 0, 8.28, 0.5, 1),
    "truck_drive_2": ("truck_drive_2.wav", 0, 8.45, 0.5, 1),
}
# Loops that may be more like static than make_places.py allows, and why.
ALLOWED = {
    "wind_open_7": "Nik picked it by ear. Its right side measures about -21 dB.",
}
# Loops whose hiss is removed: everything above this many Hz goes.
HIGHEST = {"fog": 4000, "enemy_march": 2000, "truck_drive": 2000}
RUMBLE = 60  # Hz. Phones can't play what is below it, and on big speakers it would drown the rest.
MOST_LOW = 6  # dB. How far deep tones, which only big speakers play, may lift a loop above its level.
HOP = 441  # Samples between two measurements of how the sound rises.


def read(path: Path, speed: float, highest: int) -> np.ndarray:
    filters = f"aresample={RATE},asetrate={round(RATE * speed)}"
    if highest:
        filters += f",lowpass=f={highest},lowpass=f={highest}"
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-af", filters, "-ac", "2", "-ar", str(RATE), "-f", "f32le", "-"],
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, "<f4").reshape(-1, 2).astype(float).T


def rises(side: np.ndarray) -> np.ndarray:
    """How sharply the sound rises, every hundredth of a second. Knocks stand out in it."""
    frames = side[:len(side) // HOP * HOP].reshape(-1, HOP)
    rise = np.maximum(np.diff(np.log(np.sqrt(np.mean(frames**2, axis=1)) + 1e-4)), 0)
    return rise - rise.mean()


def loop(sides: np.ndarray, overlap: float) -> np.ndarray:
    """Fade the end into the start, cut where the two sound most alike, so that a rhythm goes on."""
    fade = int(overlap * RATE)
    start = rises(sides[:, :fade].mean(axis=0))
    late = sides.shape[1] - 2 * fade
    end = rises(sides[:, late:].mean(axis=0))
    likeness = [np.dot(start, end[at:at + len(start)]) for at in range(len(end) - len(start) + 1)]
    cut = late + int(np.argmax(likeness)) * HOP
    curve = np.linspace(0, np.pi / 2, fade)
    out = sides[:, :cut].copy()
    out[:, :fade] = out[:, :fade] * np.sin(curve) + sides[:, cut:cut + fade] * np.cos(curve)
    return out


def prepare(folder: Path, name: str, recording: str, start: float, end: float, overlap: float,
            speed: float) -> np.ndarray:
    place = name.rstrip("0123456789").rstrip("_")
    sides = read(folder / recording, speed, HIGHEST.get(place, 0))
    if not place.startswith("wind"):
        # It has a place on the map, so the game decides what comes from the left and the right.
        sides = sides.mean(axis=0, keepdims=True)
    sides = np.stack([band(side, RUMBLE) for side in sides])[:, int(start * RATE):int(end * RATE)]
    sides = loop(sides, overlap)
    whole = 10 * np.log10(np.mean(sides**2))
    return sides * 10 ** ((LOOPS[place][0] - max(average(sides), whole - MOST_LOW)) / 20)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder", type=Path)
    parser.add_argument("names", nargs="*")
    parser.add_argument("--out", type=Path, default=OUT)
    options = parser.parse_args()
    for name in options.names or RECORDINGS:
        sides = prepare(options.folder, name, *RECORDINGS[name])
        static = max(hiss(side) for side in sides)
        if static > MOST_HISS and name not in ALLOWED:
            raise ValueError(f"{name} sounds like static: {static:.1f} dB")
        write(sides, options.out / f"{name}.ogg")
        print(f"{name}: {sides.shape[1] / RATE:.1f} s, static {static:.1f} dB")


if __name__ == "__main__":
    main()
