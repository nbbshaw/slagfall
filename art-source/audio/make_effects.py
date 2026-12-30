#!/usr/bin/env python3
"""Make every sound effect in game/audio/effects/ from code.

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
#
# Nik asked for less static, so steady noise is not used anywhere. Noise is only for the first
# instant of a crack. Everything after that is made of notes: stone, metal, glass or a voice.

def stones(rng, count, first, spread, low, high, length):
    """Loose stones knocking together. Each is a short dull note, not a burst of noise.

    Keep them well below the pitch of metal_gathered, or a player counting pickups counts stones too.
    """
    parts = []
    for _ in range(count):
        f = rng.uniform(low, high)
        knock = struck(0.12, [(f, 1, 45), (f * 1.58, 0.4, 60), (f * 2.71, 0.06, 90)])
        parts.append((first + rng.exponential(spread), rng.uniform(0.15, 0.6), knock))
    return place(parts, length)


def slag_landed(rng, size):
    """A deep blow, the ground ringing like a struck boulder, then stones settling."""
    length = 1.1 + 0.6 * size
    low = 95 - 15 * size
    thump = tone(glide(low * 3.2, low * 0.5, length, 9), length) * decay(length, 5.5 - size)
    base = rng.uniform(175, 195) - 22 * size
    boulder = struck(length, [(base * r, a, d + 3 - size) for r, a, d in
                              [(1, 1, 5), (1.47, 0.9, 6), (2.09, 0.8, 7), (2.96, 0.6, 9), (4.3, 0.45, 13), (6.2, 0.3, 19)]])
    crack = band(rng.standard_normal(seconds(length)), 400, 3000) * decay(length, 75)
    settle = stones(rng, 9 * size, 0.12, 0.16 * size, 180, 480, length)
    return room(drive(1.1 * thump + 0.8 * boulder, 2.5) + 0.5 * crack + 0.45 * settle, rng, 0.35, 0.5 + 0.4 * size, 1800)


def slag_cooled(rng, cold):
    """Shrinking metal: a ping, then smaller ones. Cold slag only knocks."""
    length = 0.9
    base = rng.uniform(520, 640) * (0.5 if cold else 1)
    ping = struck(length, [(base, 1, 9), (base * 2.41, 0.6, 14), (base * 4.13, 0.35, 22)])
    if cold:
        return 0.6 * band(ping, 0, 900) * decay(length, 10) + stones(rng, 3, 0.0, 0.03, 260, 420, length)
    ticks = place([(rng.uniform(0.08, 0.5), 0.35, struck(0.08, [(base * rng.choice([1.5, 2, 3]), 1, 50)])) for _ in range(4)], length)
    return ping + ticks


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
        parts.append((at + 0.02, 1.0, fade(mouth, 0.015, 0.04)))
        at += length + 0.015
    return place(parts, at + 0.03)


def radio(speech):
    """Put a voice through a small radio, between two soft beeps of the talk button."""
    beep = fade(tone(1180, 0.035, (1, 0.2)), 0.004, 0.015)
    length = len(speech) / RATE + 0.16
    mix = place([(0, 0.22, beep), (0.06, 1, speech / np.max(np.abs(speech))), (length - 0.05, 0.18, beep)], length)
    return band(drive(mix, 1.6), 380, 3000, 3)


def crew_ordered(rng):
    return radio(voice(rng, 3, 128))


def crew_arrived(rng):
    return radio(voice(rng, 2, 122))


def crew_finished(rng):
    return radio(voice(rng, 4, 120))


def crew_recovered(rng):
    return radio(voice(rng, 4, 128, falling=False))


def crew_sheltered(rng):
    """A heavy hatch: latch, thud, and the lock turning home."""
    latch = struck(0.12, [(1400, 1, 60), (2350, 0.6, 80), (3900, 0.3, 110)])
    thud = drive(tone(glide(210, 75, 0.5, 18), 0.5) * decay(0.5, 11), 3)
    ring = struck(0.6, [(312, 0.5, 9), (497, 0.4, 12), (811, 0.25, 16)])
    lock = struck(0.15, [(640, 1, 40), (1010, 0.6, 55)])
    return room(place([(0, 0.5, latch), (0.09, 1, thud), (0.09, 0.6, ring), (0.34, 0.45, lock)], 0.9), rng, 0.25, 0.5)


def crew_hurt(rng):
    """A short shout that breaks upwards."""
    return radio(voice(rng, 2, 185, falling=False))


def crew_down(rng):
    """The voice sinks and slows, then only the radio's tone is left, and it stops."""
    speech = voice(rng, 3, 165)
    # Reading it ever more slowly makes it sink, like a tape running down.
    speed = np.linspace(1, 0.45, int(len(speech) * 1.35))
    speech = np.interp(np.cumsum(speed), np.arange(len(speech)), speech, right=0) * np.linspace(1, 0.3, len(speed))
    carrier = fade(tone(620, 0.75, (1, 0.2)), 0.05, 0.02)
    return place([(0, 1, radio(speech)), (0.7, 0.3, carrier)], 1.5)


def crew_awaits_treatment(rng):
    """A slow distress beacon."""
    beep = fade(tone(740, 0.14, (1, 0.3, 0.1)), 0.01, 0.05)
    return band(place([(0, 1, beep), (0.3, 1, beep), (0.6, 0.6, beep)], 0.85), 420, 2900, 3)


def crew_saved_shelter(rng):
    """Heard from inside: a dull thud on a thick roof, and small stones rolling off it."""
    thud = drive(tone(glide(260, 90, 0.7, 12), 0.7) * decay(0.7, 8), 3)
    return room(band(thud, 0, 900) + 0.6 * stones(rng, 7, 0.1, 0.12, 500, 1500, 0.7), rng, 0.3, 0.5, 1500)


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
    # Energy running over the dome: a fast, falling warble.
    warble = glide(base * 5, base * 2, length, 7) * (1 + 0.05 * np.sin(2 * np.pi * 34 * times(length)))
    zap = tone(warble, length, (1, 0.3)) * decay(length, 13 - 2 * size)
    push = tone(glide(230 - 30 * size, 60, length, 11), length) * decay(length, 7 - size)
    return room(0.7 * bell + 0.35 * zap + 0.35 * size * push, rng, 0.35, 0.7, 5000)


def shield_failed(rng):
    """Glass breaks, and the power runs down."""
    length = 1.9
    shards = np.zeros(seconds(length))
    for _ in range(38):
        pitch = rng.uniform(1300, 6000)
        piece = struck(0.35, [(pitch, 1, rng.uniform(12, 40)), (pitch * 1.73, 0.5, 40)])
        shards += place([(rng.exponential(0.13), rng.uniform(0.1, 0.5), piece)], length)
    snap = band(rng.standard_normal(seconds(length)), 400, 4000) * decay(length, 80)
    drop = drive(saw(glide(420, 38, length, 2.4), length, 14) * decay(length, 1.9), 1.5)
    return room(0.8 * shards + 0.6 * snap + 0.55 * band(drop, 90, 1800), rng, 0.3, 0.8, 4500)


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
    tooth = struck(0.04, [(1150, 1, 110), (2650, 0.7, 150)]) + struck(0.04, [(610, 0.5, 120)])
    gap = rng.uniform(0.035, 0.05)
    return place([(n * gap, rng.uniform(0.6, 1), tooth) for n in range(rng.integers(5, 9))], 0.5)


def shield_repaired(rng):
    """Three quick glassy notes, as the dome knits together."""
    notes = 990 * np.array([1, 1.125, 1.335, 1.5])[rng.permutation(4)[:3]]
    return place([(0.07 * n, 1 - 0.2 * n, struck(0.3, [(f, 1, 16), (f * 2, 0.3, 26)])) for n, f in enumerate(notes)], 0.45)


# The pad.

def pad_damaged(rng):
    """Thick plate struck hard, bending, with broken pieces dropping."""
    length = 1.8
    hit = drive(tone(glide(260, 48, length, 8), length) * decay(length, 5), 4)
    bent = struck(length, [(143, 1, 3), (231, 0.9, 3.5), (377, 0.8, 5), (592, 0.6, 6), (931, 0.5, 9), (1510, 0.3, 14)])
    groan = band(saw(glide(310, 170, length, 3), length, 12), 150, 1500) * decay(length, 4)
    crack = band(rng.standard_normal(seconds(length)), 300, 3000) * decay(length, 70)
    pieces = stones(rng, 10, 0.2, 0.25, 220, 520, length)
    return room(hit + 0.8 * bent + 0.3 * groan + 0.5 * crack + 0.4 * pieces, rng, 0.3, 0.9, 2200)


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
    """The sky opens: a low chord swells like thunder, and slag whistles down far away."""
    length = 4.0
    t = times(length)
    shape = np.minimum(t / 1.4, 1) ** 2 * np.exp(-np.maximum(t - 1.6, 0) * 1.6)
    # Low notes a little apart beat against each other, which rolls without any hiss.
    thunder = sum(saw(f * (1 + 0.01 * np.sin(2 * np.pi * rng.uniform(0.3, 0.9) * t)), length, 20)
                  for f in (55, 58.3, 73.4, 77.8, 110, 116.5)) / 6
    roll = 0.75 + 0.25 * np.sin(2 * np.pi * 5.5 * t + 2 * np.sin(2 * np.pi * 0.7 * t))
    mix = drive(band(thunder, 60, 900) * shape * roll, 3)
    for _ in range(6):
        f, last = rng.uniform(900, 1700), rng.uniform(0.9, 1.5)
        whistle = tone(np.linspace(f, f * 0.45, seconds(last)), last, (1, 0.15)) * np.sin(np.pi * times(last) / last) ** 2
        mix += place([(rng.uniform(0.3, 2.3), rng.uniform(0.04, 0.09), whistle)], length)
    return room(mix, rng, 0.45, 1.5, 1800)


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
