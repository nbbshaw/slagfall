#!/usr/bin/env python3
"""Make the music in game/audio/music/ from code.

Four layers of one 16-bar loop, all the same length and in the same chords, so that the
game can fade any of them in or out at any moment.

Run: python3 art-source/audio/make_music.py
Needs numpy, and ffmpeg with libvorbis.
"""

import subprocess
from pathlib import Path

import numpy as np

from synth import RATE, band, decay, drive, fade, glide, room, saw, seconds, struck, times, tone

OUT = Path(__file__).resolve().parents[2] / "game" / "audio" / "music"
BEAT = 31500  # Samples, which is exactly 84 beats a minute.
BEATS = 64
LENGTH = BEAT * BEATS
# Two bars each, as notes above D. Mostly minor, and it never quite comes home.
CHORDS = [(0, 3, 7), (-4, 0, 3), (-7, -4, 0), (-5, -2, 2), (0, 3, 7), (3, 7, 10), (-2, 2, 5), (-5, -1, 2)]


def pitch(note: float, octave: int = 0) -> float:
    return 146.83 * 2 ** (note / 12 + octave)


class Layer:
    """Stereo, and a circle: what runs past the end comes back at the start."""

    def __init__(self):
        self.sides = np.zeros((2, LENGTH))

    def add(self, beat: float, signal: np.ndarray, level: float, pan: float = 0) -> None:
        at = (round(beat * BEAT) + np.arange(len(signal))) % LENGTH
        for side, gain in enumerate((np.cos((pan + 1) * np.pi / 4), np.sin((pan + 1) * np.pi / 4))):
            np.add.at(self.sides[side], at, signal * level * gain)

    def finish(self, seed: int, wet: float, tail: float, high: float, level: float) -> np.ndarray:
        self.sides = np.stack([room(side, np.random.default_rng([seed, n]), wet, tail, high, wrap=True)
                               for n, side in enumerate(self.sides)])
        self.sides *= 10 ** (level / 20) / np.sqrt(np.mean(self.sides**2))
        return 0.89 * np.tanh(self.sides / 0.89)


def calm() -> np.ndarray:
    """Lonely and vast: slow chords, a few far-off notes of struck metal."""
    rng = np.random.default_rng(1)
    layer = Layer()
    length = 10 * BEAT / RATE
    swell = np.sin(np.pi * times(length) / length) ** 0.8
    for index, chord in enumerate(CHORDS):
        for note in chord:
            for side in (-1, 1):
                reed = band(saw(pitch(note) * (1 + 0.003 * side), length, 16), 120, 900)
                layer.add(index * 8 - 1, reed * swell, 0.16, 0.7 * side)
        layer.add(index * 8 - 1, tone(pitch(chord[0], -1), length, (1, 0.5, 0.25)) * swell, 0.22)
    for bar in range(0, 16):
        if rng.random() < 0.7:
            chord = CHORDS[bar // 2]
            f = pitch(chord[rng.integers(3)], 2)
            bell = struck(3.0, [(f, 1, 1.8), (f * 2.0, 0.4, 3), (f * 2.76, 0.25, 5)])
            layer.add(bar * 4 + rng.choice([0, 1.5, 2.5]), fade(bell, 0.004), 0.16, rng.uniform(-0.6, 0.6))
    return layer.finish(1, 0.9, 3.5, 2600, -25)


def pulse() -> np.ndarray:
    """Time is running out: a muted, steady engine under a ticking relay."""
    layer = Layer()
    accents = [1, 0.45, 0.6, 0.45, 0.85, 0.45, 0.6, 0.7]
    rng = np.random.default_rng(2)
    for eighth in range(BEATS * 2):
        root = CHORDS[eighth // 16][0]
        pluck = band(saw(pitch(root, -1), 0.3, 20), 70, 1100) * decay(0.3, 12)
        layer.add(eighth / 2, fade(drive(pluck, 2)), 0.5 * accents[eighth % 8])
        tick = band(rng.standard_normal(seconds(0.05)), 2500, 7000) * decay(0.05, 120)
        layer.add(eighth / 2, tick, 0.12 * accents[(eighth + 2) % 8], 0.4 if eighth % 2 else -0.4)
    return layer.finish(2, 0.2, 0.8, 2500, -24)


def fall() -> np.ndarray:
    """Slag is coming down: big drums, an anvil and low brass."""
    layer = Layer()
    rng = np.random.default_rng(3)
    drum = drive(tone(glide(190, 58, 0.8, 16), 0.8) * decay(0.8, 6), 3)
    drum += 0.4 * band(rng.standard_normal(seconds(0.8)), 200, 1800) * decay(0.8, 30)
    anvil = struck(0.9, [(587, 1, 7), (921, 0.7, 9), (1543, 0.6, 12), (2489, 0.4, 18)])
    pattern = [(0, 1), (1.5, 0.6), (2, 0.8), (3, 0.5), (3.5, 0.75)]
    for bar in range(16):
        for beat, level in pattern + ([(2.5, 0.5), (3.25, 0.5), (3.75, 0.8)] if bar % 4 == 3 else []):
            layer.add(bar * 4 + beat, fade(drum), 0.8 * level, rng.uniform(-0.3, 0.3))
        layer.add(bar * 4 + (1 if bar % 2 else 3), fade(anvil), 0.22, 0.5 if bar % 2 else -0.5)
        root = CHORDS[bar // 2][0]
        length = 1.5
        for note in (root, root + 7, root + 12):
            opening = np.minimum(times(length) * 6, 1) * decay(length, 1.6)
            brass = band(saw(pitch(note, -1), length, 30), 80, 1500) * opening
            layer.add(bar * 4, fade(brass, 0.03, 0.2), 0.3)
    return layer.finish(3, 0.35, 1.4, 2200, -20)


def salvage() -> np.ndarray:
    """The race for metal: quick, bright notes over light drums."""
    layer = Layer()
    rng = np.random.default_rng(4)
    order = [0, 1, 2, 1, 0, 2, 1, 2]
    for step in range(BEATS * 4):
        chord = CHORDS[step // 32]
        note = chord[order[step % 8]] + (12 if step % 16 >= 12 else 0)
        pluck = tone(pitch(note, 1), 0.28, (1, 0.5, 0.3, 0.15)) * decay(0.28, 14)
        layer.add(step / 4, fade(pluck), 0.3 if step % 4 == 0 else 0.2, 0.5 * np.sin(step * np.pi / 8))
        if step % 4 == 2:
            hat = band(rng.standard_normal(seconds(0.06)), 5000, 11000) * decay(0.06, 80)
            layer.add(step / 4, hat, 0.12, 0.2)
    kick = drive(tone(glide(170, 60, 0.3, 25), 0.3) * decay(0.3, 14), 2.5)
    for beat in range(BEATS):
        layer.add(beat, fade(kick), 0.4)
    return layer.finish(4, 0.35, 1.0, 4500, -24)


def save(name: str, sides: np.ndarray) -> None:
    samples = np.round(sides.T * 32767).astype("<i2").tobytes()
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "s16le", "-ar", str(RATE), "-ac", "2", "-i", "-",
         "-c:a", "libvorbis", "-q:a", "2", "-map_metadata", "-1", "-fflags", "+bitexact",
         "-flags:a", "+bitexact", str(OUT / f"{name}.ogg")],
        input=samples, check=True)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for maker in (calm, pulse, fall, salvage):
        save(maker.__name__, maker())
        print(maker.__name__)


if __name__ == "__main__":
    main()
