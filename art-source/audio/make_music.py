#!/usr/bin/env python3
"""Make the music of a run in game/audio/music/ from code.

There are three sets, each with a key, a tempo and 16 bars of chords. A set has three layers for
danger, and two long pieces for the calm. Everything in a set fits together, so that the game can
fade any of it in or out at any moment. run_music.gd plays one calm piece for each fall.

Run: python3 art-source/audio/make_music.py [part of a file name]
Needs numpy, and ffmpeg with libvorbis.
"""

import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass
from functools import lru_cache
from pathlib import Path

import numpy as np

from synth import RATE, band, decay, drive, fade, glide, room, saw, seconds, struck, times, tone

OUT = Path(__file__).resolve().parents[2] / "game" / "audio" / "music"
BEAT = 31500  # Samples, which is exactly 84 beats a minute.
# Two bars each, as notes above D. Mostly minor, and it never quite comes home.
CHORDS = [(0, 3, 7), (-4, 0, 3), (-7, -4, 0), (-5, -2, 2), (0, 3, 7), (3, 7, 10), (-2, 2, 5), (-5, -1, 2)]
BARS = 16  # Of a layer. A calm piece is several times as long.
STEPS = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def pitch(note: float, octave: int = 0) -> float:
    return 146.83 * 2 ** (note / 12 + octave)


def named(name: str) -> int:
    """The number of a note such as C#5 or Bb4, counted from D3 as in pitch()."""
    return STEPS[name[0]] + name.count("#") - name.count("b") + 12 * (int(name[-1]) - 3) - 2


class Score:
    """Stereo, for a number of beats. A loop is a circle: its end runs into its start."""

    def __init__(self, beats: float, loop: bool, beat: int = BEAT):
        self.sides = np.zeros((2, round(beats * beat)))
        self.loop = loop
        self.beat = beat

    def add(self, beat: float, signal: np.ndarray, level: float, pan: float = 0) -> None:
        at = round(beat * self.beat) + np.arange(len(signal))
        if self.loop:
            at %= self.sides.shape[1]
        else:
            at = at[at < self.sides.shape[1]]
            signal = signal[: len(at)]
        for side, gain in enumerate((np.cos((pan + 1) * np.pi / 4), np.sin((pan + 1) * np.pi / 4))):
            np.add.at(self.sides[side], at, signal * level * gain)

    def mix(self, part: "Score", level: float) -> None:
        """Add a part, this many dB from the others while it plays, however its notes are made."""
        power = np.mean(part.sides**2, axis=0)
        heard = power > np.max(power) * 1e-4
        self.sides += part.sides * 10 ** (level / 20) / np.sqrt(np.mean(power[heard]))

    def finish(self, seed: int, wet: float, tail: float, high: float, level: float) -> np.ndarray:
        """The level is the average loudness in dB."""
        sides = np.stack([room(side, np.random.default_rng([seed, n]), wet, tail, high, wrap=self.loop)
                          for n, side in enumerate(self.sides)])
        if not self.loop:
            sides = np.stack([fade(side, 0.002, 3.0) for side in sides])
        sides *= 10 ** (level / 20) / np.sqrt(np.mean(sides**2))
        return 0.89 * np.tanh(sides / 0.89)


# Instruments. None has any hiss in it, because a loop with hiss sounds like static.

@lru_cache(maxsize=None)
def strings(f: float, length: float) -> np.ndarray:
    """Three soft players, slightly apart."""
    t = times(length + 0.9)
    wobble = 1 + 0.003 * np.minimum(t, 1) * np.sin(2 * np.pi * 5.1 * t)
    body = sum(saw(f * cents * wobble, len(t) / RATE, 14) for cents in (0.996, 1.0, 1.005))
    return fade(band(body, 160, 1700), min(0.7, length / 2), 0.9)


@lru_cache(maxsize=None)
def flute(f: float, length: float) -> np.ndarray:
    t = times(length + 0.12)
    wobble = 1 + 0.005 * np.clip(t - 0.35, 0, 1) * np.sin(2 * np.pi * 5.3 * t)
    swell = 0.75 + 0.25 * np.sin(np.pi * np.minimum(t / length, 1))
    return fade(tone(f * wobble, len(t) / RATE, (1, 0.32, 0.14, 0.05)) * swell, 0.07, 0.14)


@lru_cache(maxsize=None)
def horn(f: float, length: float) -> np.ndarray:
    t = times(length + 0.25)
    wobble = 1 + 0.004 * np.minimum(t / 1.5, 1) * np.sin(2 * np.pi * 4.8 * t)
    return fade(band(saw(f * wobble, len(t) / RATE, 14), 150, 1300), 0.09, 0.3)


@lru_cache(maxsize=None)
def string(f: float, length: float) -> np.ndarray:
    """A plucked string. High overtones die first, as on a guitar."""
    length = min(length + 1.2, 3.5)
    t = times(length)
    out = np.zeros(len(t))
    for number in range(1, 15):
        if f * number < 7000:
            shape = np.sin(np.pi * number * 0.21) / number**1.15
            out += shape * np.sin(2 * np.pi * f * number * t) * np.exp(-(1.3 + 0.55 * number) * t)
    return fade(out, 0.002, 0.3)


@lru_cache(maxsize=None)
def keys(f: float, length: float) -> np.ndarray:
    """A soft electric piano."""
    length = min(length + 1.0, 4.0)
    t = times(length)
    bite = 1.1 * np.exp(-3.5 * t) * np.sin(2 * np.pi * f * t)
    return fade(np.sin(2 * np.pi * f * t + bite) * np.exp(-1.1 * t), 0.004, 0.4)


@lru_cache(maxsize=None)
def wood(f: float, length: float) -> np.ndarray:
    """A bar of wood, as on a marimba."""
    return fade(struck(1.0, [(f, 1, 5), (f * 3.93, 0.22, 16), (f * 9.2, 0.05, 40)]), 0.002)


@lru_cache(maxsize=None)
def box(f: float, length: float) -> np.ndarray:
    """A music box."""
    return fade(struck(2.6, [(f, 1, 1.9), (f * 2, 0.3, 3.2), (f * 5.4, 0.1, 14)]), 0.002)


@lru_cache(maxsize=None)
def bass(f: float, length: float) -> np.ndarray:
    """Its overtones carry the note on a phone, which cannot play the lowest one."""
    length = min(length + 0.3, 3.0)
    return fade(tone(f, length, (1, 0.6, 0.4, 0.2, 0.1)) * decay(length, 1.6), 0.01, 0.25)


def tap(f: float) -> np.ndarray:
    """A tap on hollow wood, which keeps time without hiss."""
    return struck(0.12, [(f, 1, 60), (f * 1.52, 0.5, 80), (f * 2.7, 0.2, 110)])


def drum(rng) -> np.ndarray:
    hit = drive(tone(glide(190, 58, 0.8, 16), 0.8) * decay(0.8, 6), 3)
    return fade(hit + 0.2 * band(rng.standard_normal(seconds(0.8)), 200, 1400) * decay(0.8, 40))


# Sets.

@dataclass
class Set:
    beat: int  # In samples.
    chords: list  # As notes above D3, two bars each.
    drums: list  # The beats of a bar with a drum, and how hard.
    fill: list  # Added in every fourth bar.
    run: list  # Which note of the chord each quick note of the salvage plays. 3 to 5 are an octave up.
    stab: object  # What plays the chords of the fall.


def chord_names(*names: str) -> list:
    return [tuple(named(note) for note in name.split()) for name in names]


SETS = {
    "ash": Set(BEAT, CHORDS, [(0, 1), (1.5, 0.6), (2, 0.8), (3, 0.5), (3.5, 0.75)],
               [(2.5, 0.5), (3.25, 0.5), (3.75, 0.8)], [0, 1, 2, 1, 0, 2, 1, 2, 0, 1, 2, 1, 3, 5, 4, 5], horn),
    "lamp": Set(34800, chord_names("F3 A3 C4", "C3 E3 G3", "D3 F3 A3", "Bb2 D3 F3", "F3 A3 C4", "A2 C3 E3",
                                   "G2 Bb2 D3", "C3 E3 G3"),
                [(0, 1), (0.75, 0.6), (1.5, 0.75), (2, 0.9), (3, 0.7)], [(2.5, 0.6), (3.25, 0.6), (3.5, 0.8)],
                [0, 2, 3, 2, 4, 2, 3, 2, 0, 2, 3, 2, 5, 4, 3, 2], strings),
    "ridge": Set(27600, chord_names("A2 C3 E3", "F2 A2 C3", "C3 E3 G3", "G2 B2 D3", "A2 C3 E3", "D3 F3 A3",
                                    "F2 A2 C3", "E2 G2 B2"),
                 [(0, 1), (1, 0.55), (1.5, 0.55), (2, 0.9), (3, 0.6)], [(2.5, 0.6), (2.75, 0.5), (3.5, 0.9)],
                 [0, 1, 2, 3, 2, 1, 0, 1, 2, 3, 4, 3, 2, 1, 2, 1], horn),
}


def pulse(style: Set) -> np.ndarray:
    """Time is running out: a muted, steady engine under a ticking of wood."""
    score = Score(BARS * 4, True, style.beat)
    accents = [1, 0.45, 0.6, 0.45, 0.85, 0.45, 0.6, 0.7]
    for eighth in range(BARS * 8):
        root = style.chords[eighth // 16][0]
        pluck = band(saw(pitch(root, -1), 0.3, 20), 70, 1100) * decay(0.3, 12)
        score.add(eighth / 2, fade(drive(pluck, 2)), 0.5 * accents[eighth % 8])
        score.add(eighth / 2, tap(1100 if eighth % 4 else 830), 0.1 * accents[(eighth + 2) % 8],
                  0.4 if eighth % 2 else -0.4)
    return score.finish(2, 0.2, 0.8, 2500, -24)


def fall(style: Set) -> np.ndarray:
    """Slag is coming down: big drums, an anvil and low chords."""
    score = Score(BARS * 4, True, style.beat)
    rng = np.random.default_rng(3)
    anvil = struck(0.9, [(587, 1, 7), (921, 0.7, 9), (1543, 0.6, 12), (2489, 0.4, 18)])
    for bar in range(BARS):
        for beat, level in style.drums + (style.fill if bar % 4 == 3 else []):
            score.add(bar * 4 + beat, drum(rng), 0.8 * level, rng.uniform(-0.3, 0.3))
        score.add(bar * 4 + (1 if bar % 2 else 3), fade(anvil), 0.18, 0.5 if bar % 2 else -0.5)
        root = style.chords[bar // 2][0]
        for note in (root, root + 7, root + 12):
            stab = style.stab(pitch(note, -1), 1.5)
            score.add(bar * 4, stab * decay(len(stab) / RATE, 1.2), 0.3)
    return score.finish(3, 0.35, 1.4, 2200, -20)


def salvage(style: Set) -> np.ndarray:
    """The race for metal: quick, bright notes over light drums."""
    score = Score(BARS * 4, True, style.beat)
    for step in range(BARS * 16):
        chord = style.chords[step // 32]
        which = style.run[step % 16]
        note = chord[which % 3] + 12 * (which // 3)
        pluck = tone(pitch(note, 1), 0.28, (1, 0.5, 0.3, 0.15)) * decay(0.28, 14)
        score.add(step / 4, fade(pluck), 0.3 if step % 4 == 0 else 0.2, 0.5 * np.sin(step * np.pi / 8))
        if step % 4 == 2:
            score.add(step / 4, tap(1650), 0.08, 0.2)
    kick = drive(tone(glide(170, 60, 0.3, 25), 0.3) * decay(0.3, 14), 2.5)
    for beat in range(BARS * 4):
        score.add(beat, fade(kick), 0.4)
    return score.finish(4, 0.35, 1.0, 4500, -24)


# Calm pieces. A tune is one line for each chord: note:beats, with - for a rest.

@dataclass
class Piece:
    style: str
    bars: int
    tune: str
    lead: object
    second: object  # Takes over the tune later on.
    figure: object  # Plays the broken chords.
    order: list  # Which notes the figure plays, an eighth each. None is a rest.


PIECES = {
    "ash_calm_1": Piece("ash", 48, """
        A4:3 D5:1 F5:2 E5:1 D5:1
        D5:3 C5:1 Bb4:4
        Bb4:2 D5:2 G5:3 F5:1
        E5:4 C5:2 A4:2
        A4:3 D5:1 F5:2 G5:1 A5:1
        A5:3 G5:1 F5:2 C5:2
        E5:3 G5:1 E5:2 D5:2
        C#5:4 -:1 A4:1 B4:1 C#5:1""", flute, horn, string, [0, 2, 3, 4, 5, 4, 3, 2]),
    "ash_calm_2": Piece("ash", 48, """
        -:1 F5:1 E5:1 D5:5
        -:1 F5:1 D5:1 Bb4:5
        -:1 D5:1 Bb4:1 G4:5
        C5:2 E5:2 A4:4
        -:1 A5:1 F5:1 D5:5
        -:1 G5:1 F5:1 C5:5
        -:1 E5:1 G5:1 E5:3 D5:2
        E5:3 C#5:5""", keys, strings, wood, [0, None, 3, 2, None, 4, None, 3]),
    "lamp_calm_1": Piece("lamp", 48, """
        C5:1.5 D5:0.5 F5:2 A5:3 G5:1
        G5:2 E5:2 C5:4
        A4:1.5 D5:0.5 F5:3 E5:1 D5:2
        D5:3 C5:1 Bb4:4
        C5:1.5 D5:0.5 F5:2 A5:3 C6:1
        C6:1 A5:3 E5:4
        G5:1.5 A5:0.5 Bb5:3 A5:1 G5:2
        E5:3 F5:1 G5:4""", keys, flute, string, [0, 3, 2, 4, 1, 3, 2, 4]),
    "lamp_calm_2": Piece("lamp", 48, """
        F5:1 A5:1 G5:0.5 F5:1.5 C5:4
        E5:1 G5:1 F5:0.5 E5:1.5 C5:4
        D5:1 F5:1 E5:0.5 D5:1.5 A4:2 D5:2
        F5:3 D5:1 Bb4:4
        A5:1 C6:1 Bb5:0.5 A5:1.5 F5:4
        E5:1 A5:1 G5:0.5 E5:1.5 C5:4
        D5:1 G5:1 F5:0.5 D5:1.5 Bb4:2 D5:2
        E5:2 G5:2 C5:4""", flute, string, wood, [0, None, 2, 3, None, 2, 4, None]),
    "ridge_calm_1": Piece("ridge", 64, """
        E4:3 A4:1 C5:4
        C5:3 A4:1 F4:4
        G4:3 C5:1 E5:4
        D5:3 B4:1 G4:4
        A4:2 C5:1 E5:5
        F5:3 E5:1 D5:4
        C5:3 A4:1 C5:4
        B4:6 -:2""", horn, flute, string, [0, 2, 3, 4, 5, 4, 3, 2]),
    "ridge_calm_2": Piece("ridge", 64, """
        E5:1 A5:1 C6:1 B5:1 A5:4
        C5:1 F5:1 A5:1 G5:1 F5:4
        E5:1 G5:1 C6:1 B5:1 G5:4
        B5:1 A5:1 G5:1 D5:5
        A5:1 C6:1 E6:1 D6:1 C6:4
        A5:1 D6:1 C6:1 A5:1 F5:4
        A5:1 G5:1 F5:1 C5:5
        E5:2 G5:2 B5:4""", box, strings, keys, [0, None, 2, None, 3, None, 2, None]),
}


def notes_of(tune: str) -> list:
    """The tune as (beat, length, note)."""
    notes = []
    for number, line in enumerate(tune.strip().splitlines()):
        beat = number * 8
        for word in line.split():
            name, length = word.split(":")
            if name != "-":
                notes.append((beat, float(length), named(name)))
            beat += float(length)
        assert beat == number * 8 + 8, f"The line does not fill two bars: {line}"
    return notes


def calm(name: str) -> np.ndarray:
    """A tune for quiet work. It thins out twice, which leaves room for the sounds of the place."""
    piece = PIECES[name]
    style = SETS[piece.style]
    rng = np.random.default_rng([5, sorted(PIECES).index(name)])
    second = style.beat / RATE
    parts = {part: Score(piece.bars * 4, True, style.beat) for part in ("lead", "second", "figure", "pad", "bass", "bell")}

    def play(part: str, voice, beat: float, beats: float, note: float, level: float = 1, pan: float = 0) -> None:
        # Nobody plays exactly on the beat, or equally loud.
        early = rng.normal(0, 0.006) / second
        parts[part].add(beat + early, voice(pitch(note), beats * second), level * rng.uniform(0.85, 1), pan)

    end = piece.bars
    thin = (32, 40)
    long = end > 48
    for bar in range(end):
        chord = style.chords[bar % BARS // 2]
        spread = [note + 12 * octave for octave in range(3) for note in chord]
        quiet = thin[0] <= bar < thin[1] or bar >= end - 2
        if bar % 2 == 0:
            for number, note in enumerate(spread[:4]):
                play("pad", strings, bar * 4, 8, note, 0.8 if number else 1, 0.5 * (-1) ** number)
        if quiet:
            if bar % 2 == 0:
                for step, note in enumerate((spread[5], spread[4])):
                    play("bell", box, bar * 4 + 2 + 3 * step, 3, note + 12, 1, 0.5 - step)
            continue
        for step, which in enumerate(piece.order):
            if which is not None:
                play("figure", piece.figure, bar * 4 + step / 2, 1, spread[which], 1 if step % 4 == 0 else 0.7,
                     0.45 * np.sin(step * np.pi / 4))
        if bar >= 8:
            play("bass", bass, bar * 4, 2.5, chord[0] - 12)
            play("bass", bass, bar * 4 + 2.5, 1.5, chord[0] - 5 if bar % 2 else chord[0] - 12, 0.7)

    # Second half of the tune first, as if from afar, then all of it. Then the other player.
    for first_bar, skip, until, part, voice in (
            [(0, 8, 16, "lead", piece.lead), (16, 0, 16, "lead", piece.lead), (32, 8, 14, "second", piece.second)]
            + ([(48, 0, 14, "second", piece.second)] if long else [])):
        for beat, beats, note in notes_of(piece.tune):
            if skip * 4 <= beat < until * 4:
                play(part, voice, first_bar * 4 + beat, beats, note, 1, -0.15 if part == "lead" else 0.2)
                if part == "second" and long and first_bar == 48:
                    play("lead", piece.lead, first_bar * 4 + beat, beats, note, 0.6, -0.15)

    score = Score(end * 4, True, style.beat)
    for part, level in (("lead", 0), ("second", -1), ("figure", -5), ("pad", -8), ("bass", -7), ("bell", -6)):
        score.mix(parts[part], level)
    return score.finish(10 + len(name), 0.45, 2.6, 3200, -25)


LAYERS = {f"{style}_{maker.__name__}": (maker, SETS[style]) for style in SETS for maker in (pulse, fall, salvage)}
LAYERS |= {name: (calm, name) for name in PIECES}


def save(name: str, sides: np.ndarray) -> None:
    samples = np.round(sides.T * 32767).astype("<i2").tobytes()
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "s16le", "-ar", str(RATE), "-ac", "2", "-i", "-",
         "-c:a", "libvorbis", "-q:a", "2", "-map_metadata", "-1", "-fflags", "+bitexact",
         "-flags:a", "+bitexact", str(OUT / f"{name}.ogg")],
        input=samples, check=True)


def make(name: str) -> str:
    maker, about = LAYERS[name]
    save(name, maker(about))
    return name


def main(wanted: str = "") -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    with ProcessPoolExecutor(4) as pool:
        for name in pool.map(make, [name for name in LAYERS if wanted in name]):
            print(name)


if __name__ == "__main__":
    main(*sys.argv[1:2])
