#!/usr/bin/env python3
"""Make the sound effects in game/audio/effects/ from code, apart from the beacon's, which are
recordings with a record each in art-source/audio/records/.

Run: python3 art-source/audio/make_effects.py [name ...]
Needs numpy. The same script always gives the same files.
"""

import sys
import wave
import zlib
from pathlib import Path

import numpy as np

from synth import (RATE, band, decay, drive, fade, glide, loudness, place, room, saw, seconds, struck, times, tone)

OUT = Path(__file__).resolve().parents[2] / "game" / "audio" / "effects"


# Slag: low and heavy.

def slag_landed(rng, size):
    length = 1.1 + 0.6 * size
    low = 95 - 15 * size
    thump = tone(glide(low * 3.2, low * 0.5, length, 9), length) * decay(length, 5.5 - size)
    crack = band(rng.standard_normal(seconds(length)), 500, 5000) * decay(length, 38 - 6 * size)
    rubble = band(rng.standard_normal(seconds(length)), 120, 900 - 120 * size) * decay(length, 5 - size)
    grit = np.zeros(seconds(length))
    for _ in range(10 * size):
        at = 0.08 + rng.exponential(0.12 * size)
        stone = band(rng.standard_normal(seconds(0.05)), 700, 4000) * decay(0.05, 90)
        grit += place([(at, rng.uniform(0.1, 0.5), stone)], length)
    hiss = band(rng.standard_normal(seconds(length)), 3000, 9000) * decay(length, 2.5) * np.minimum(times(length) * 4, 1)
    body = drive(1.1 * thump + 1.6 * rubble, 3)
    return room(body + 0.9 * crack + 0.5 * grit + 0.05 * hiss, rng, 0.35, 0.5 + 0.4 * size, 1800)


def slag_cooled(rng, cold):
    """Shrinking metal: a ping and a breath of steam. Cold slag only knocks."""
    length = 0.9
    base = rng.uniform(520, 640) * (0.5 if cold else 1)
    ping = struck(length, [(base, 1, 9), (base * 2.41, 0.6, 14), (base * 4.13, 0.35, 22)])
    if cold:
        knock = band(rng.standard_normal(seconds(length)), 150, 900) * decay(length, 40)
        return 0.6 * band(ping, 0, 900) * decay(length, 10) + knock
    steam = band(rng.standard_normal(seconds(length)), 2500, 8000) * decay(length, 6) * np.minimum(times(length) * 12, 1)
    ticks = place([(rng.uniform(0.05, 0.5), 0.35, struck(0.06, [(base * 5.2, 1, 90)])) for _ in range(4)], length)
    return ping + 0.3 * steam + ticks


# Crews: radio voices. No real words, so that nothing needs translating.

def voice(rng, syllables, pitch, falling=True):
    """Speech-like sound: a buzzing throat shaped by moving mouth resonances."""
    vowels = [(730, 1090, 2440), (530, 1840, 2480), (390, 1990, 2550), (570, 840, 2410), (440, 1020, 2240)]
    parts, at = [], 0.0
    for number in range(syllables):
        length = rng.uniform(0.09, 0.16)
        turn = 1 - 0.05 * number if falling else 1 + 0.08 * number
        curve = pitch * turn * (1 + 0.06 * np.sin(np.pi * np.arange(seconds(length)) / seconds(length)))
        throat = saw(curve, length, 30)
        first = vowels[rng.integers(len(vowels))]
        mouth = sum(band(throat, f * 0.88, f * 1.12, 3) * level for f, level in zip(first, (1, 0.8, 0.5)))
        breath = band(rng.standard_normal(seconds(0.035)), 1500, 3400) * decay(0.035, 60)
        parts += [(at, 0.25, breath), (at + 0.02, 1.0, fade(mouth, 0.015, 0.04))]
        at += length + 0.015
    return place(parts, at + 0.03)


def radio(rng, speech, noise=0.05):
    """Put a voice through a cheap radio, between two clicks of the talk button."""
    click = band(rng.standard_normal(seconds(0.03)), 900, 3000) * decay(0.03, 130)
    length = len(speech) / RATE + 0.14
    mix = place([(0, 0.5, click), (0.05, 1, speech / np.max(np.abs(speech))), (length - 0.05, 0.4, click)], length)
    mix += noise * band(rng.standard_normal(len(mix)), 500, 3000)
    return band(drive(mix, 3), 420, 2900, 4)


def crew_ordered(rng):
    return radio(rng, voice(rng, 3, 128))


def crew_arrived(rng):
    return radio(rng, voice(rng, 2, 122))


def crew_finished(rng):
    return radio(rng, voice(rng, 4, 120))


def crew_recovered(rng):
    return radio(rng, voice(rng, 4, 128, falling=False), 0.03)


def crew_sheltered(rng):
    """A heavy hatch: latch, thud, seal."""
    latch = struck(0.12, [(1400, 1, 60), (2350, 0.6, 80), (3900, 0.3, 110)])
    thud = drive(tone(glide(210, 75, 0.5, 18), 0.5) * decay(0.5, 11), 3)
    ring = struck(0.6, [(312, 0.5, 9), (497, 0.4, 12), (811, 0.25, 16)])
    seal = band(rng.standard_normal(seconds(0.3)), 1800, 6000) * decay(0.3, 12)
    return room(place([(0, 0.5, latch), (0.09, 1, thud), (0.09, 0.6, ring), (0.2, 0.25, seal)], 0.9), rng, 0.25, 0.5)


def crew_hurt(rng):
    """A shout cut up by static."""
    speech = voice(rng, 2, 175)
    speech *= np.repeat(rng.uniform(0.2, 1, 60), len(speech) // 60 + 1)[: len(speech)]
    return radio(rng, speech, 0.35)


def crew_down(rng):
    """The radio breaks up, then only the carrier tone is left, and it stops."""
    speech = radio(rng, voice(rng, 2, 160), 0.4)
    static = band(rng.standard_normal(seconds(0.5)), 600, 3000) * decay(0.5, 5)
    carrier = fade(tone(620, 0.75, (1, 0.2)), 0.05, 0.02)
    return place([(0, 1, speech), (0.35, 0.8, static), (0.7, 0.35, carrier)], 1.5)


def crew_awaits_treatment(rng):
    """A slow distress beacon."""
    beep = fade(tone(740, 0.14, (1, 0.3, 0.1)), 0.01, 0.05)
    return band(place([(0, 1, beep), (0.3, 1, beep), (0.6, 0.6, beep)], 0.85), 420, 2900, 3)


def crew_saved_shelter(rng):
    """Heard from inside: a dull thud on a thick roof, and dust."""
    thud = drive(tone(glide(260, 90, 0.7, 12), 0.7) * decay(0.7, 8), 3)
    dust = band(rng.standard_normal(seconds(0.7)), 900, 3000) * decay(0.7, 9)
    rattle = place([(0.1 + 0.05 * n, 0.5 / (n + 1), struck(0.08, [(930, 1, 60), (1480, 0.6, 70)])) for n in range(5)], 0.7)
    return room(band(thud, 0, 900) + 0.15 * dust + 0.5 * rattle, rng, 0.3, 0.5, 1500)


# Shields: smooth, glassy and electric.

def shield_hum(length, base):
    wobble = 1 + 0.004 * np.sin(2 * np.pi * 6 * times(length))
    return sum(tone(base * step * wobble, length, (1, 0.3, 0.12)) for step in (1, 1.5, 2.01)) / 3


def shield_placed(rng):
    thunk = drive(tone(glide(240, 90, 0.35, 22), 0.35) * decay(0.35, 14), 2)
    motor = band(saw(glide(140, 320, 0.7, 3), 0.7), 200, 2200) * np.sin(np.pi * times(0.7) / 0.7)
    return place([(0, 1, thunk), (0.12, 0.35, motor), (0.8, 0.45, thunk)], 1.2)


def shield_ready(rng):
    length = 1.3
    rise = shield_hum(length, glide(165, 330, length, 5)) * np.minimum(times(length) * 5, 1) * decay(length, 2)
    chime = struck(0.9, [(660, 1, 5), (990, 0.7, 6), (1980, 0.3, 9)])
    return room(place([(0, 0.8, rise), (0.38, 0.5, chime)], length), rng, 0.3, 0.8, 5000)


def shield_saved(rng):
    """Something was under a shield when slag came down close by."""
    return room(struck(1.0, [(523, 1, 5), (784, 0.7, 6), (1568, 0.3, 9), (2093, 0.15, 12)])
                * np.minimum(times(1.0) * 60, 1), rng, 0.4, 0.8, 5000)


def shield_held(rng, size):
    length = 0.8 + 0.35 * size
    base = 520 / (1 + 0.3 * size)
    bell = struck(length, [(base * r, a, d) for r, a, d in
                           [(1, 1, 4), (1.51, 0.8, 5), (2.27, 0.6, 7), (3.42, 0.45, 9), (5.1, 0.3, 14)]])
    zap = band(rng.standard_normal(seconds(length)), 1200, 7000) * decay(length, 16 - 3 * size)
    zap *= 0.6 + 0.4 * np.sign(np.sin(2 * np.pi * 57 * times(length)))
    push = tone(glide(230 - 30 * size, 60, length, 11), length) * decay(length, 7 - size)
    return room(0.7 * bell + 0.5 * zap + 0.35 * size * push, rng, 0.35, 0.7, 5000)


def shield_failed(rng):
    """Glass breaks, and the power runs down."""
    length = 1.9
    shards = np.zeros(seconds(length))
    for _ in range(38):
        pitch = rng.uniform(1300, 6000)
        piece = struck(0.35, [(pitch, 1, rng.uniform(12, 40)), (pitch * 1.73, 0.5, 40)])
        shards += place([(rng.exponential(0.13), rng.uniform(0.1, 0.5), piece)], length)
    snap = band(rng.standard_normal(seconds(length)), 400, 8000) * decay(length, 26)
    drop = drive(saw(glide(420, 38, length, 2.4), length, 14) * decay(length, 1.9), 1.5)
    return room(0.8 * shards + 0.9 * snap + 0.55 * band(drop, 90, 1800), rng, 0.3, 0.8, 4500)


# Work: small, dry and varied, because these repeat every second.

def metal_gathered(rng):
    base = rng.uniform(900, 1300)
    clink = struck(0.25, [(base, 1, 30), (base * 1.83, 0.7, 38), (base * 2.94, 0.4, 50)])
    return place([(0, 1, clink), (rng.uniform(0.06, 0.1), 0.5, clink)], 0.3)


def rare_metal_gathered(rng):
    base = rng.uniform(1450, 1700)
    chime = struck(0.5, [(base, 1, 11), (base * 1.5, 0.7, 13), (base * 2.76, 0.3, 20)])
    return place([(0, 0.6, metal_gathered(rng)), (0.07, 1, chime)], 0.6)


def pad_repaired(rng):
    """Two or three turns of a ratchet."""
    tooth = struck(0.04, [(1150, 1, 110), (2650, 0.7, 150)]) + 0.5 * band(rng.standard_normal(seconds(0.04)), 800, 4000) * decay(0.04, 140)
    gap = rng.uniform(0.035, 0.05)
    return place([(n * gap, rng.uniform(0.6, 1), tooth) for n in range(rng.integers(5, 9))], 0.5)


def shield_repaired(rng):
    """A short crackle of welding."""
    length = 0.38
    hot = np.repeat((rng.random(76) > 0.35).astype(float), seconds(length) // 76 + 1)[: seconds(length)]
    arc = band(rng.standard_normal(seconds(length)), 1500, 7000) * hot
    buzz = band(saw(100, length, 40), 300, 3000)
    return (arc + 0.35 * buzz) * np.sin(np.pi * times(length) / length)


# The pad.

def pad_damaged(rng):
    length = 1.8
    hit = drive(tone(glide(260, 48, length, 8), length) * decay(length, 5), 4)
    bent = struck(length, [(143, 1, 3), (231, 0.9, 3.5), (377, 0.8, 5), (592, 0.6, 6), (931, 0.5, 9), (1510, 0.3, 14)])
    crunch = drive(band(rng.standard_normal(seconds(length)), 200, 3000) * decay(length, 13), 4)
    return room(hit + 0.7 * bent + 0.6 * crunch, rng, 0.3, 0.9, 2200)


# Phases of the fall.

def horn(pitch, length):
    """A big industrial horn: several detuned reeds that open up as they get louder."""
    reeds = sum(saw(pitch * cents, length, 30) for cents in (0.994, 1.0, 1.007, 1.498)) / 4
    swell = np.minimum(times(length) * 7, 1)
    return fade(drive(band(reeds, 90, 700) + swell * band(reeds, 700, 2200), 2) * swell, 0.02, 0.25)


def warning_started(rng):
    return room(place([(0, 1, horn(110, 0.9)), (1.15, 1, horn(110, 0.9)), (2.3, 1, horn(116.5, 1.5))], 4.6),
                rng, 0.5, 1.6, 2200)


def fall_started(rng):
    """The sky tears open: a roar that swells and stays under what follows."""
    length = 4.0
    t = times(length)
    shape = np.minimum(t / 1.4, 1) ** 2 * np.exp(-np.maximum(t - 1.6, 0) * 1.6)
    roar = band(rng.standard_normal(seconds(length)), 70, 700) + 0.4 * band(rng.standard_normal(seconds(length)), 700, 2600)
    roar *= 1 + 0.35 * band(rng.standard_normal(seconds(length)), 0, 9) * 60
    whine = tone(1250 - 230 * t, length, (1, 0.4)) * 0.08
    return room(drive((roar + whine) * shape, 2), rng, 0.4, 1.5, 1800)


def salvage_started(rng):
    """All clear: two rising notes on struck steel."""
    note = lambda f: struck(1.8, [(f, 1, 2.6), (f * 2, 0.6, 4), (f * 3.01, 0.35, 6), (f * 5.4, 0.12, 12)])
    return room(place([(0, 0.8, note(293.7)), (0.28, 1, note(440))], 2.3), rng, 0.4, 1.2, 4000)


def calm_started(rng):
    swell = np.sin(np.pi * times(2.2) / 2.2) ** 2
    chord = sum(tone(f, 2.2, (1, 0.35, 0.15)) for f in (293.7, 349.2, 440)) / 3
    return room(chord * swell, rng, 0.5, 1.2, 3000)


def run_survived(rng):
    brass = lambda f, n: fade(band(saw(f, n) + saw(f * 1.004, n), 100, 1900), 0.05, 0.4)
    parts = [(0, 0.8, brass(146.8, 0.5)), (0.45, 0.8, brass(220, 0.5))]
    parts += [(0.9, 0.6, brass(f, 2.6)) for f in (146.8, 220, 293.7, 370)]
    return room(place(parts, 4.4), rng, 0.5, 1.6, 3500)


def pad_lost(rng):
    length = 4.8
    drop = band(saw(glide(196, 49, length, 0.9), length, 30), 60, 1400) * decay(length, 0.7)
    toll = struck(length, [(110, 1, 0.9), (164, 0.6, 1.2), (262, 0.6, 1.7), (415, 0.35, 2.5), (660, 0.2, 4)])
    return room(place([(0, 1, pad_damaged(rng)), (0.1, 0.5, drop), (0.9, 0.9, toll)], length), rng, 0.5, 1.8, 2000)


# Interface: short and dry.

def order_refused(rng):
    knock = struck(0.07, [(330, 1, 55), (495, 0.6, 70), (1240, 0.3, 120)])
    return place([(0, 1, knock), (0.1, 1, knock * 0.9)], 0.22)


# How loud each sound is, in dB, and how many versions it has. Sounds that repeat every
# second are the quietest. An entry's third item is passed to the function.
EFFECTS = {
    "slag_landed_small": (-17, 3, slag_landed, 1),
    "slag_landed_medium": (-14, 3, slag_landed, 2),
    "slag_landed_large": (-11, 3, slag_landed, 3),
    "slag_cooled": (-25, 3, slag_cooled, False),
    "slag_cold": (-25, 2, slag_cooled, True),
    "crew_ordered": (-21, 4, crew_ordered),
    "crew_arrived": (-24, 3, crew_arrived),
    "crew_finished": (-23, 2, crew_finished),
    "crew_recovered": (-21, 2, crew_recovered),
    "crew_sheltered": (-20, 2, crew_sheltered),
    "crew_hurt": (-17, 2, crew_hurt),
    "crew_down": (-16, 1, crew_down),
    "crew_awaits_treatment": (-22, 1, crew_awaits_treatment),
    "crew_saved_shelter": (-19, 2, crew_saved_shelter),
    "shield_placed": (-20, 1, shield_placed),
    "shield_ready": (-20, 1, shield_ready),
    "shield_saved": (-21, 1, shield_saved),
    "shield_held_small": (-18, 2, shield_held, 1),
    "shield_held_medium": (-16, 2, shield_held, 2),
    "shield_held_large": (-14, 2, shield_held, 3),
    "shield_failed": (-13, 1, shield_failed),
    "shield_repaired": (-31, 4, shield_repaired),
    "metal_gathered": (-31, 5, metal_gathered),
    "rare_metal_gathered": (-28, 4, rare_metal_gathered),
    "pad_repaired": (-31, 4, pad_repaired),
    "pad_damaged": (-12, 2, pad_damaged),
    "warning_started": (-14, 1, warning_started),
    "fall_started": (-15, 1, fall_started),
    "salvage_started": (-18, 1, salvage_started),
    "calm_started": (-23, 1, calm_started),
    "run_survived": (-16, 1, run_survived),
    "pad_lost": (-13, 1, pad_lost),
    "order_refused": (-22, 1, order_refused),
}


def make(name: str, version: int) -> np.ndarray:
    level, _, maker, *extra = EFFECTS[name]
    # Its own seed for each file, so that changing one sound leaves the others alone.
    rng = np.random.default_rng([zlib.crc32(name.encode()), version])
    signal = fade(band(maker(rng, *extra), 35), end=0.08)
    signal *= 10 ** ((level - loudness(signal)) / 20)
    peak = np.max(np.abs(signal))
    # Round off peaks above -1 dB instead of cutting them.
    return signal if peak < 0.89 else 0.89 * np.tanh(signal / 0.89)


def main(names: list[str]) -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name in names or EFFECTS:
        for version in range(1, EFFECTS[name][1] + 1):
            samples = np.round(make(name, version) * 32767).astype("<i2")
            with wave.open(str(OUT / f"{name}_{version}.wav"), "wb") as file:
                file.setnchannels(1)
                file.setsampwidth(2)
                file.setframerate(RATE)
                file.writeframes(samples.tobytes())
        print(name)


if __name__ == "__main__":
    main(sys.argv[1:])
