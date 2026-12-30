#!/usr/bin/env python3
"""Make the menu, win and loss music in game/audio/music/ from code.

All three share one tune and the key and tempo of the layers in make_music.py. The menu loops.
The other two play once, and leave room at the start for the sound of the run ending.

Run: python3 art-source/audio/make_themes.py
Needs numpy, and ffmpeg with libvorbis.
"""

import numpy as np

from make_music import BEAT, CHORDS, OUT, pitch, save
from synth import RATE, band, decay, drive, fade, glide, room, saw, seconds, struck, times, tone

# The tune, as (beat, length in beats, note above D). The menu plays it over CHORDS.
TUNE = [
    (0, 3, 0), (3, 3, 7), (6, 1, 5), (7, 1, 3), (8, 4, 3), (12, 2, 2), (14, 2, 0),
    (16, 3, 0), (19, 3, 8), (22, 1, 7), (23, 1, 5), (24, 6, 7),
    (32, 3, 0), (35, 3, 7), (38, 1, 10), (39, 1, 12), (40, 4, 10), (44, 4, 7),
    (48, 3, 5), (51, 1, 7), (52, 2, 5), (54, 2, 2), (56, 4, 2), (60, 4, -1),
]
# After a win it turns to major, and climbs home.
WIN_TUNE = [
    (4, 1.5, 0), (5.5, 2.5, 7), (8, 2, 9), (10, 1, 7), (11, 1, 5), (12, 3, 7), (15, 1, 4),
    (16, 2, 12), (18, 1, 9), (19, 1, 7), (20, 2, 5), (22, 2, 9),
    (24, 1.5, 8), (25.5, 2.5, 12), (28, 3, 14), (31, 1, 10), (32, 10, 12),
]
WIN_CHORDS = [
    (4, 4, (0, 4, 7)), (8, 4, (-7, -3, 0)), (12, 4, (-5, -1, 2)), (16, 4, (-3, 0, 4)), (20, 4, (-7, -3, 0)),
    (24, 4, (-4, 0, 3)), (28, 4, (-2, 2, 5)), (32, 11, (0, 4, 7)),
]
# After a loss it falls instead, and slows down.
LOSS_TUNE = [
    (6, 3, 7), (9, 1, 5), (10, 2, 3), (12, 3, 3), (15, 1, 2), (16, 2, 0),
    (18, 2, 0), (20, 1, -2), (21, 3, -4), (24, 4, -5), (28, 7, 0),
]
LOSS_CHORDS = [(5, 7, (0, 3, 7)), (12, 6, (-4, 0, 3)), (18, 6, (-7, -4, 0)), (24, 4, (-5, 0, 2)), (28, 10, (0, 7, 12))]


class Score:
    """Stereo, for a number of beats. A loop is a circle: its end runs into its start."""

    def __init__(self, beats: float, loop: bool):
        self.sides = np.zeros((2, round(beats * BEAT)))
        self.loop = loop

    def add(self, beat: float, signal: np.ndarray, level: float, pan: float = 0) -> None:
        at = round(beat * BEAT) + np.arange(len(signal))
        if self.loop:
            at %= self.sides.shape[1]
        else:
            at = at[at < self.sides.shape[1]]
            signal = signal[: len(at)]
        for side, gain in enumerate((np.cos((pan + 1) * np.pi / 4), np.sin((pan + 1) * np.pi / 4))):
            np.add.at(self.sides[side], at, signal * level * gain)

    def finish(self, seed: int, wet: float, tail: float, high: float, level: float) -> np.ndarray:
        """The level is the average loudness in dB, as in make_music.py."""
        sides = np.stack([room(side, np.random.default_rng([seed, n]), wet, tail, high, wrap=self.loop)
                          for n, side in enumerate(self.sides)])
        if not self.loop:
            sides = np.stack([fade(side, 0.002, 3.0) for side in sides])
        sides *= 10 ** (level / 20) / np.sqrt(np.mean(sides**2))
        return 0.89 * np.tanh(sides / 0.89)


def pad(score: Score, beat: float, beats: float, chord, level: float, high: float = 900) -> None:
    """A slow chord that swells in and dies away, a beat past each end."""
    length = (beats + 2) * BEAT / RATE
    swell = np.sin(np.pi * times(length) / length) ** 0.8
    for note in chord:
        for side in (-1, 1):
            reed = band(saw(pitch(note) * (1 + 0.003 * side), length, 16), 120, high)
            score.add(beat - 1, reed * swell, 0.16 * level, 0.7 * side)
    score.add(beat - 1, tone(pitch(chord[0], -1), length, (1, 0.5, 0.25)) * swell, 0.22 * level)


def horn(note: float, beats: float, octave: int = 0) -> np.ndarray:
    """A far-off horn. The wobble comes in late, as a player's would."""
    length = beats * BEAT / RATE + 0.25
    t = times(length)
    wobble = 1 + 0.004 * np.minimum(t / 1.5, 1) * np.sin(2 * np.pi * 4.8 * t)
    return fade(band(saw(pitch(note, octave) * wobble, length, 14), 150, 1300), 0.09, 0.3)


def bell(note: float, octave: int = 2) -> np.ndarray:
    """The struck metal of the calm layer."""
    f = pitch(note, octave)
    return fade(struck(3.0, [(f, 1, 1.8), (f * 2, 0.4, 3), (f * 2.76, 0.25, 5)]), 0.004)


def drum() -> np.ndarray:
    return fade(drive(tone(glide(150, 62, 1.0, 14), 1.0) * decay(1.0, 5), 2.5))


def menu() -> np.ndarray:
    """Twice through the tune: lonely on bells, then warm, with a horn and a slow heartbeat."""
    score = Score(128, loop=True)
    for index, chord in enumerate(CHORDS * 2):
        warm = index >= len(CHORDS)
        pad(score, index * 8, 8, chord, 1.0, 1200 if warm else 800)
        if warm:
            for step in range(16):
                note = (chord + (chord[0] + 12, chord[2], chord[1]))[step % 6]
                pluck = fade(tone(pitch(note, 1), 0.7, (1, 0.4, 0.15)) * decay(0.7, 6))
                score.add(index * 8 + step / 2, pluck, 0.1, 0.5 * np.sin(step * np.pi / 4))
            for beat, level in ((0, 1), (0.5, 0.6), (4, 0.8), (4.5, 0.5)):
                score.add(index * 8 + beat, drum(), 0.16 * level)
    for beat, beats, note in TUNE:
        score.add(beat, bell(note, 1), 0.3, -0.2)
        score.add(64 + beat, horn(note, beats), 0.32, -0.15)
        if beats >= 3:
            score.add(64 + beat + 1, bell(note), 0.1, 0.5)
    return score.finish(11, 0.8, 3.2, 2800, -24)


def win() -> np.ndarray:
    """The tune in major. Rises to beat 32, then rings out."""
    score = Score(46, loop=False)
    for beat, beats, chord in WIN_CHORDS:
        pad(score, beat, beats, chord, 0.6 if beat == 4 else 1.0, 1100 + 25 * beat)
        for step in range(int(beats * 2) if 8 <= beat < 32 else 0):
            pluck = fade(tone(pitch(chord[step % 3], 1), 0.5, (1, 0.5, 0.25)) * decay(0.5, 8))
            score.add(beat + step / 2, pluck, 0.14, 0.5 * np.sin(step * np.pi / 4))
    for beat, beats, note in WIN_TUNE:
        score.add(beat, horn(note, beats), 0.4, -0.15)
        if beat >= 16:
            score.add(beat, horn(note, beats, -1), 0.25, 0.25)
            score.add(beat, bell(note), 0.12, 0.4)
    score.add(32, horn(4, 10), 0.22, 0.3)
    score.add(32, horn(7, 10), 0.22, 0.1)
    for beat, level in ((16, 0.6), (20, 0.6), (24, 0.8), (26, 0.5), (28, 0.8), (30, 0.6), (31, 0.7), (31.5, 0.8), (32, 1.2)):
        score.add(beat, drum(), 0.35 * level)
    for number, note in enumerate((0, 4, 7, 12)):
        score.add(33 + number, bell(note), 0.2, 0.6 - 0.4 * number)
    return score.finish(12, 0.6, 2.8, 3500, -22)


def loss() -> np.ndarray:
    """The tune sinks to a bare fifth. The last two bells are how the menu tune begins."""
    score = Score(42, loop=False)
    for beat, beats, chord in LOSS_CHORDS:
        pad(score, beat, beats, chord, 0.8, 700)
    for beat, beats, note in LOSS_TUNE:
        score.add(beat, horn(note, beats), 0.36, -0.1)
    for beat, note in ((32, 0), (35, 7)):
        score.add(beat, bell(note, 1), 0.28, 0.2)
    return score.finish(13, 0.9, 3.5, 2200, -23)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for maker in (menu, win, loss):
        save(maker.__name__, maker())
        print(maker.__name__)


if __name__ == "__main__":
    main()
