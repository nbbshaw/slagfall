#!/usr/bin/env python3
"""Make the background sounds of places in game/audio/places/ from code.

Most are loops, and every loop is a circle: what runs past the end comes back at the start, so
it never clicks. Each sound has several versions, which end in _1, _2 and so on.

Players hear steady noise as static. So each place is made of things they can recognise, such as
drips, insects, creaks and gusts that whistle, with gaps between them. `hiss` guards this.

Run: python3 art-source/audio/make_places.py [name ...]
Needs numpy, and ffmpeg with libvorbis.
"""

import subprocess
import sys
import zlib
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

from synth import RATE, band, decay, drive, fade, glide, loudness, room, saw, seconds, struck, times, tone

OUT = Path(__file__).resolve().parents[2] / "game" / "audio" / "places"


def noise(rng, length: float, low: float = 0, high: float = 0, order: int = 2) -> np.ndarray:
    """Noise between low and high, in hertz, that loops. Its average level is always 1."""
    size = seconds(length)
    freqs = np.maximum(np.fft.rfftfreq(size, 1 / RATE), 1e-3)
    gain = np.ones_like(freqs)
    gain[0] = 0
    if low:
        gain /= np.sqrt(1 + (low / freqs) ** (2 * order))
    if high:
        gain /= np.sqrt(1 + (freqs / high) ** (2 * order))
    out = np.fft.irfft(np.fft.rfft(rng.standard_normal(size)) * gain, size)
    return out / np.sqrt(np.mean(out**2))


def drift(rng, length: float, speed: float) -> np.ndarray:
    """A level that wanders between 0 and 1, about `speed` times a second, and loops."""
    return 0.5 + 0.5 * np.tanh(noise(rng, length, high=speed, order=4))


def around(parts, length: float) -> np.ndarray:
    """Add (start in seconds, level, signal) parts together. Ends run into the start."""
    out = np.zeros(seconds(length))
    for start, level, signal in parts:
        np.add.at(out, (seconds(start) + np.arange(len(signal))) % len(out), level * signal)
    return out


def whole(freq: float, length: float) -> float:
    """The nearest pitch that fits a whole number of waves into the loop."""
    return round(freq * length) / length


def hollow(length: float, sides, tail: float = 2.5, wet: float = 0.8, high: float = 2400, rng=None) -> np.ndarray:
    """Put both sides of a loop into a wide space."""
    return np.stack([room(side, rng, wet, tail, high, wrap=True) for side in sides])


def spread(rng, parts, length: float) -> np.ndarray:
    """Give each (start, level, signal) its own place between left and right."""
    left, right = [], []
    for start, level, signal in parts:
        turn = rng.uniform(0.15, 0.85) * np.pi / 2
        left.append((start, level * np.cos(turn), signal))
        right.append((start, level * np.sin(turn), signal))
    return np.stack([around(left, length), around(right, length)])


# Single things that a player can recognise.

def whistle(rng, length: float, low: float, high: float, width: float = 7) -> np.ndarray:
    """One gust that whistles past an edge: it rises, wanders and dies away. No hiss, because it
    is a tone whose strength and pitch shake `width` times a second."""
    size = seconds(length)
    rise = np.sin(np.pi * np.linspace(0, 1, size) ** rng.uniform(0.7, 1.3))
    pitch = low + (high - low) * rise**1.5
    slow = lambda speed: np.interp(np.linspace(0, 1, size), np.linspace(0, 1, int(length * speed) + 2),
                                   rng.standard_normal(int(length * speed) + 2))
    phase = 2 * np.pi * np.cumsum(pitch * (1 + 0.012 * slow(3))) / RATE + 0.9 * slow(width)
    shake = np.clip(0.75 + 0.3 * slow(width), 0.1, 1.5)
    return (np.sin(phase) + 0.22 * np.sin(2 * phase) + 0.06 * np.sin(3 * phase)) * shake * rise**2


def drip(rng, low=520, high=950) -> np.ndarray:
    """A drop that falls into a pool."""
    pitch = rng.uniform(low, high)
    return fade(tone(np.linspace(pitch, pitch * 1.4, seconds(0.11)), 0.11, (1, 0.15)) * decay(0.11, 32), 0.003)


def bubble(rng, low=150, high=380) -> np.ndarray:
    """Thick liquid: a blip that rises as the bubble opens."""
    start = rng.uniform(low, high)
    length = rng.uniform(0.1, 0.24)
    return fade(tone(np.linspace(start, start * 1.8, seconds(length)), length, (1, 0.35, 0.1)) * decay(length, 12), 0.01, 0.03)


def insect(rng, pitch: float, pulses: int, rate: float) -> np.ndarray:
    """One call of a cricket: a few quick pulses of one clear tone."""
    pulse = np.sin(np.pi * times(0.6 / rate) / (0.6 / rate)) ** 2 * tone(pitch, 0.6 / rate, (1, 0.12))
    return around([(n / rate, 0.6 + 0.4 * n / pulses, pulse) for n in range(pulses)], pulses / rate)


def croak(rng, pitch: float) -> np.ndarray:
    """Something soft and round that calls from under the caps."""
    length = rng.uniform(0.28, 0.5)
    throat = tone(np.linspace(pitch, pitch * rng.uniform(1.1, 1.35), seconds(length)), length, (1, 0.7, 0.35, 0.15))
    return throat * (0.55 + 0.45 * np.sin(2 * np.pi * 24 * times(length))) * np.sin(np.pi * times(length) / length)


def creak(rng, low=55, high=80) -> np.ndarray:
    """Heavy metal that leans: it sticks and slips, so its pitch slides."""
    length = rng.uniform(1.0, 1.9)
    curve = rng.uniform(low, high) * (1 + 0.35 * np.sin(np.linspace(0, rng.uniform(2, 5), seconds(length))))
    groan = saw(curve, length, 40)
    body = sum(band(groan, f * 0.93, f * 1.07, 3) for f in rng.uniform(260, 950, 3))
    return body / np.max(np.abs(body)) * np.sin(np.pi * times(length) / length) ** 1.5


def chime(rng, notes) -> np.ndarray:
    """A thin blade of glass that another one touches."""
    pitch = rng.choice(notes)
    return fade(struck(1.6, [(pitch, 1, 3.2), (pitch * 2.74, 0.25, 7), (pitch * 5.2, 0.06, 14)]), 0.006, 0.3)


def pop(rng) -> np.ndarray:
    """A spark in a camp fire: a tiny knock with a pitch of its own, never a burst of noise."""
    pitch = np.exp(rng.uniform(np.log(380), np.log(1900)))
    return fade(struck(0.04, [(pitch, 1, 140), (pitch * 1.63, 0.5, 190)]), 0.0004, 0.01)


def stone(rng) -> np.ndarray:
    pitch = rng.uniform(650, 1300)
    return fade(struck(0.07, [(pitch, 1, 75), (pitch * 1.52, 0.6, 95), (pitch * 2.31, 0.3, 130)]), 0.001)


def tumble(rng, count: int):
    """Stones that bounce down a slope, as parts for around()."""
    at, parts = 0.0, []
    for number in range(count):
        parts.append((at, rng.uniform(0.3, 1) * 0.9**number, stone(rng)))
        at += rng.uniform(0.07, 0.32)
    return parts


def at_random(rng, length: float, count: int, make, low=0.35, high=1.0):
    """One sound in each part of the loop, so that there are gaps but never a long silence."""
    return [((number + rng.uniform(0.05, 0.85)) * length / count, rng.uniform(low, high), make()) for number in range(count)]


def drone(rng, length: float, notes) -> np.ndarray:
    """Barely there: the land itself, on D and A, the notes that fit under all of the music."""
    return np.stack([sum(level * np.sin(2 * np.pi * whole(f, length) * times(length) + rng.uniform(0, 6))
                         * (0.35 + 0.65 * drift(rng, length, 0.15)) for f, level in notes) for _ in range(2)])


LOW_DRONE = ((146.8, 1), (220, 0.7), (293.7, 0.45))
HIGH_DRONE = ((220, 0.8), (293.7, 0.7), (440, 0.3))


def chorus(rng, length: float, singers):
    """Insects, as parts for around(). Each singer is a pitch, the pulses in a call, the pulses a
    second, and the seconds between calls."""
    parts = []
    for pitch, pulses, rate, every in singers:
        level = rng.uniform(0.16, 0.3)
        count = round(length / every)
        turn = rng.uniform(0, every)
        for number in range(count):
            # Each one rests now and then.
            if rng.random() < 0.78:
                parts.append((turn + number * length / count + rng.uniform(0, 0.08), level, insect(rng, pitch, pulses, rate)))
    return parts


# Winds: stereo, and heard everywhere. Each kind of land has its own.

def wind_open(rng, length, gusts=5, low=300, high=620, creaks=2, notes=LOW_DRONE, resting=0.16, singers=(), falls=0):
    """Wide, empty land: gusts that whistle past, and old wreckage that leans in them."""
    parts = at_random(rng, length, gusts, lambda: whistle(rng, rng.uniform(4, 7.5), low * rng.uniform(0.85, 1.1), high * rng.uniform(0.8, 1.15)))
    parts += [(at, 0.55 * level, sound) for at, level, sound in at_random(rng, length, creaks, lambda: creak(rng))]
    parts += chorus(rng, length, singers)
    for at, level, _ in at_random(rng, length, falls, lambda: None):
        parts += [(at + later, 0.5 * level * loud, sound) for later, loud, sound in tumble(rng, rng.integers(3, 8))]
    return hollow(length, spread(rng, parts, length), rng=rng) + resting * drone(rng, length, notes)


def wind_canyon(rng, length, pipes=(262, 392), falls=3, drips=0):
    """Between rock walls: slow, hollow notes as over the neck of a bottle, and stones whose fall echoes."""
    parts = at_random(rng, length, 5, lambda: whistle(rng, rng.uniform(4.5, 7), rng.choice(pipes) * 0.94, rng.choice(pipes), 4))
    for at, level, _ in at_random(rng, length, falls, lambda: None):
        parts += [(at + later, 0.7 * level * loud, sound) for later, loud, sound in tumble(rng, rng.integers(3, 7))]
    parts += [(at, 0.6 * level, sound) for at, level, sound in at_random(rng, length, drips, lambda: drip(rng))]
    # The walls answer twice.
    parts += [(at + 0.6, 0.4 * level, sound) for at, level, sound in parts] + [(at + 1.25, 0.18 * level, sound) for at, level, sound in parts]
    return hollow(length, spread(rng, parts, length), 3.2, 1.0, 2200, rng) + 0.12 * drone(rng, length, LOW_DRONE)


def wind_glass(rng, length, notes, chimes, gusts=3):
    """A glass desert: blades of glass that chime when the wind moves them."""
    parts = []
    # Chimes come in small flurries, as from a wind chime, and then rest.
    for at, level, _ in at_random(rng, length, chimes, lambda: None):
        parts += [(at + rng.uniform(0, 2.2), 0.4 * level * rng.uniform(0.3, 1), chime(rng, notes)) for _ in range(rng.integers(3, 8))]
    parts += [(at, 0.5 * level, sound) for at, level, sound in
              at_random(rng, length, gusts, lambda: whistle(rng, rng.uniform(4, 7), 440, rng.uniform(620, 900)))]
    return hollow(length, spread(rng, parts, length), 3.0, 0.9, 5000, rng) + 0.12 * drone(rng, length, HIGH_DRONE)


def wind_sea(rng, length, bubbles, groans=2):
    """A sea of slag: thick bubbles that open and burst, and crust that groans as it drifts."""
    parts = []
    for at, level, _ in at_random(rng, length, bubbles, lambda: None):
        parts += [(at + rng.exponential(0.35), level * rng.uniform(0.3, 1), bubble(rng)) for _ in range(rng.integers(2, 8))]
    parts += [(at, 0.7 * level, sound) for at, level, sound in at_random(rng, length, groans, lambda: creak(rng, 42, 58))]
    return hollow(length, spread(rng, parts, length), 1.6, 0.6, 1500, rng) + 0.3 * drone(rng, length, ((110, 1), (146.8, 1), (220, 0.6), (293.7, 0.3)))


def wind_fungus(rng, length, singers, croaks, drips):
    """A fungus forest at dusk: insects that answer each other, soft croaks, and drips from the caps."""
    parts = chorus(rng, length, singers)
    parts += [(at, 0.6 * level, sound) for at, level, sound in at_random(rng, length, croaks, lambda: croak(rng, rng.uniform(170, 260)))]
    parts += [(at, 0.6 * level, sound) for at, level, sound in at_random(rng, length, drips, lambda: drip(rng))]
    return hollow(length, spread(rng, parts, length), 1.4, 0.45, 3000, rng) + 0.14 * drone(rng, length, LOW_DRONE)


def wind_ice(rng, length, drips, cracks, low, high):
    """Polar ice: a high, lonely whistle, meltwater that drips in a crevasse, and ice that tightens."""
    parts = at_random(rng, length, 4, lambda: whistle(rng, rng.uniform(4, 7), low, high * rng.uniform(0.8, 1.1)))
    parts += [(at, 0.6 * level, sound) for at, level, sound in at_random(rng, length, drips, lambda: drip(rng, 900, 1500))]
    parts += [(at, 0.45 * level, sound) for at, level, sound in at_random(rng, length, cracks, lambda: ice_chirp(rng))]
    return hollow(length, spread(rng, parts, length), 3.0, 0.9, 3600, rng) + 0.12 * drone(rng, length, HIGH_DRONE)


def wind_ruin(rng, length, creaks, drips, pipes):
    """Ruined megastructures: huge beams that creak, water in the dark, and wind in the pipes."""
    parts = [(at, 0.9 * level, sound) for at, level, sound in at_random(rng, length, creaks, lambda: creak(rng, 45, 75))]
    parts += [(at, 0.5 * level, sound) for at, level, sound in at_random(rng, length, drips, lambda: drip(rng, 420, 800))]
    parts += at_random(rng, length, 3, lambda: whistle(rng, rng.uniform(5, 8), rng.choice(pipes) * 0.96, rng.choice(pipes), 4))
    return hollow(length, spread(rng, parts, length), 4.0, 1.3, 1800, rng) + 0.16 * drone(rng, length, LOW_DRONE)


# The pad: people live here, so it is the warmest place. Its hum is on D, like the music.

def hum(length, wobble=0.0, harmonics=((1, 0.8), (2, 1), (3, 0.4), (4, 0.5), (6, 0.2), (8, 0.08))):
    """Machines under the deck. The overtones are what a phone speaker plays."""
    out = np.zeros(seconds(length))
    for harmonic, level in harmonics:
        for shift, part in ((0, 1), (3 / length, 0.5)):
            pitch = whole(73.4 * harmonic, length) + shift
            out += level * part * np.sin(2 * np.pi * pitch * times(length) + harmonic * wobble)
    return out / np.sqrt(np.mean(out**2))


def footsteps(rng, start: float, count: int):
    """Somebody walks over the deck above, as parts for around()."""
    parts = []
    for number in range(count):
        boot = tone(glide(rng.uniform(300, 350), 170, 0.12, 30), 0.12, (1, 0.5, 0.25)) * decay(0.12, 38)
        parts.append((start + number * 0.56 + rng.uniform(-0.02, 0.02), np.sin(np.pi * (number + 1) / (count + 1)), fade(boot, 0.004)))
    return parts


def pad_hum(rng, length):
    """A slow fan turns, and now and then somebody walks past."""
    t = times(length)
    blades = 0.8 + 0.2 * np.sin(2 * np.pi * whole(1.6, length) * t)
    return hum(length) * blades + room(1.5 * around(footsteps(rng, 2.0, 7), length), rng, 0.4, 0.8, 1200, wrap=True)


def pad_hum_warm(rng, length):
    """The pad at ease: softer machines under a slow glow of open fifths."""
    glow = sum(level * np.sin(2 * np.pi * whole(f, length) * times(length)) * (0.3 + 0.7 * drift(rng, length, 0.2))
               for f, level in ((293.7, 1), (440, 0.9), (587.3, 0.5), (880, 0.15)))
    return hum(length, 0, ((1, 0.8), (2, 1), (4, 0.35))) + 0.55 * glow


def pad_hum_pumps(rng, length):
    """Water for the crews: a pump that turns over slowly, and pipes that gurgle after it."""
    parts = []
    strokes = round(length / 1.5)
    for number in range(strokes):
        at = number * length / strokes
        push = tone(glide(190, 260, 0.45, 5), 0.45, (1, 0.5, 0.2)) * np.sin(np.pi * times(0.45) / 0.45) ** 2
        parts.append((at, 1.0, push))
        parts += [(at + 0.5 + rng.uniform(0, 0.6), rng.uniform(0.2, 0.5), bubble(rng, 260, 520)) for _ in range(rng.integers(2, 5))]
    return 0.7 * hum(length) + room(1.3 * around(parts, length), rng, 0.35, 0.7, 1500, wrap=True)


def pad_hum_hurt(rng, length, sagging=1.2, creaks=1, rattling=0.7):
    """The same machines struggling: the hum sags and wavers, a plate rattles, and the deck groans."""
    sag = drift(rng, length, sagging)
    strained = drive(hum(length, 0.8 * noise(rng, length, high=3)) * (0.35 + 0.65 * sag), 1.6)
    rattle = around([(n / 18, rng.uniform(0.2, 1), struck(0.05, [(412, 1, 70), (683, 0.7, 90), (1130, 0.4, 110)]))
                     for n in range(length * 18)], length)
    groans = around(at_random(rng, length, creaks, lambda: creak(rng, 48, 66)), length)
    return strained + rattling * rattle * (1 - sag) + 0.9 * groans


# Work sites: only the steady part, with no separate hits. The clink or ratchet that
# game_sound.gd plays each second sits on top.

def motor(rng, length, rate, pitch):
    """A small engine that fires `rate` times a second."""
    count = round(rate * length)
    parts = []
    for number in range(count):
        thud = tone(glide(pitch * 1.6, pitch, 0.09, 40), 0.09, (1, 0.7, 0.4, 0.2)) * decay(0.09, 38)
        parts.append((number * length / count, rng.uniform(0.75, 1), fade(thud, 0.003, 0.02)))
    return around(parts, length)


def work_gather(rng, length, rate=11, pitch=150, turns=1.5):
    """Digging metal out of slag: a labouring engine, and a dry wheel that squeaks as it turns."""
    parts = []
    for number in range(round(turns * length)):
        squeak = tone(np.linspace(610, 700, seconds(0.16)) * rng.uniform(0.98, 1.02), 0.16, (1, 0.4, 0.2))
        parts.append((number / turns, rng.uniform(0.3, 1), squeak * np.sin(np.pi * times(0.16) / 0.16) ** 2))
    return room(motor(rng, length, rate, pitch) + 0.16 * around(parts, length), rng, 0.12, 0.4, 1500, wrap=True)


def work_repair(rng, length, base=98, arm_pitch=340, swing=90, swings=1):
    """Mending: a smooth generator, and a powered arm that slowly speeds up and slows down."""
    t = times(length)
    steady = sum(level * np.sin(2 * np.pi * whole(base * n, length) * t) for n, level in ((1, 1), (2, 0.8), (3, 0.5), (4, 0.25)))
    # The pitch swings around its middle and ends where it began, so the arm loops too.
    turn = 2 * np.pi * whole(arm_pitch, length) * t + swing * np.sin(2 * np.pi * swings * t / length)
    arm = sum(level * np.sin(number * turn) for number, level in ((1, 1), (2, 0.4), (3, 0.2)))
    arm *= 0.55 + 0.45 * np.sin(2 * np.pi * 2 * t / length)
    return room(steady + 0.4 * arm, rng, 0.12, 0.4, 1500, wrap=True)


# Things that stand on the map.

def shield_hum(rng, length, notes):
    """A working shield: smooth and glassy, like the sounds of its events, but barely there."""
    t = times(length)
    glass = sum(level * np.sin(2 * np.pi * whole(f, length) * t + 0.6 * np.sin(2 * np.pi * whole(turn, length) * t))
                for f, level, turn in notes)
    return glass * (0.75 + 0.25 * np.sin(2 * np.pi * whole(0.3, length) * t))


def slag_hot(rng, length, pops):
    """Metal that is still hot, like the embers of a big fire: a low glow, and sparks that pop."""
    glow = noise(rng, length, 90, 230, 4) * (0.5 + 0.5 * drift(rng, length, 1.5))
    # Sparks come in bunches.
    parts = [(rng.uniform(0, length) + rng.exponential(0.15), rng.uniform(0.15, 1) ** 2, pop(rng)) for _ in range(int(pops * length))]
    for start in rng.uniform(0, length, int(length / 3)):
        parts += [(start + rng.exponential(0.18), rng.uniform(0.2, 1), pop(rng)) for _ in range(rng.integers(4, 10))]
    return 0.1 * glow + room(around(parts, length), rng, 0.15, 0.3, 2500, wrap=True)


# Far away: single sounds, now and then, that say the land is wide. None is a thud, a horn, a
# voice or a clear struck note, because those mean that something happened.

def far(rng, signal, high=1700, tail=2.6):
    """Take a sound a long way off: dull, soft at the start, and mostly echo."""
    wide = np.concatenate([signal, np.zeros(seconds(tail))])
    return band(0.35 * wide + room(wide, rng, 1.6, tail, high), 120, high)


def ice_chirp(rng) -> np.ndarray:
    """A crack that runs along a sheet of ice: a quick, falling chirp."""
    return fade(tone(glide(rng.uniform(1500, 2400), rng.uniform(260, 420), 0.35, 16), 0.35) * decay(0.35, 9), 0.01)


def far_creak(rng):
    """Old wreckage that leans in the wind."""
    return far(rng, creak(rng))


def far_whistle(rng):
    """A single gust in the distance."""
    return far(rng, whistle(rng, rng.uniform(2.6, 4), rng.uniform(300, 400), rng.uniform(560, 760)), 2400)


def far_cable(rng):
    """A long cable that starts to sing in a gust, and stops."""
    length = rng.uniform(2.4, 3.6)
    pitch = rng.choice([220, 293.7, 330, 440])
    sway = pitch * (1 + 0.012 * np.sin(2 * np.pi * rng.uniform(0.5, 1) * times(length)))
    return far(rng, tone(sway, length, (1, 0.5, 0.35, 0.2)) * np.sin(np.pi * times(length) / length) ** 2, 1500)


def far_stones(rng):
    """Loose stones that run down a slope."""
    return far(rng, around(tumble(rng, rng.integers(7, 14)), 4.0), 2200)


def far_shards(rng):
    """Thin shards of glass that slide down a dune. Too many and too short to hear as notes."""
    parts = [(rng.triangular(0, 0.5, 1.9), rng.uniform(0.1, 0.6),
              fade(struck(0.1, [(rng.uniform(1700, 4200), 1, 55)]), 0.004)) for _ in range(45)]
    return far(rng, around(parts, 2.1), 4200)


def far_bubbles(rng):
    """The slag sea turns over somewhere."""
    return far(rng, around([(rng.uniform(0, 1.8), rng.uniform(0.3, 1), bubble(rng, 200, 520)) for _ in range(14)], 2.3), 1500, 1.4)


def far_croaks(rng):
    """Something in the fungus calls, and another one answers."""
    pitch = rng.uniform(190, 260)
    calls = [(0, 1, croak(rng, pitch)), (0.55, 0.8, croak(rng, pitch)), (rng.uniform(1.4, 1.9), 0.6, croak(rng, pitch * 1.3))]
    return far(rng, around(calls, 2.6), 2000, 1.6)


def far_ice(rng):
    """Ice that tightens in the cold."""
    parts = [(number * rng.uniform(0.3, 0.5), rng.uniform(0.3, 0.8), ice_chirp(rng)) for number in range(rng.integers(2, 5))]
    return far(rng, around(parts, 2.6), 2800)


# Every sound: its loudness in dB, and one entry for each version with the length of its loop in
# seconds and its settings. Loops count the average of what a phone speaker can play, where the
# calm music measures -28. Those with a place on the map are this loud only close by.
LOOPS = {
    "wind_open": (-43, wind_open, [
        (28, {}),
        # Warm: lower gusts, and no wreckage.
        (33, dict(gusts=4, low=230, high=400, creaks=0, resting=0.3)),
        # Restless: many short gusts.
        (30, dict(gusts=8, low=360, high=760, creaks=1)),
        # Still: one or two gusts, and more creaking.
        (36, dict(gusts=2, low=280, high=520, creaks=4, notes=HIGH_DRONE, resting=0.24)),
        # Dusk: a few insects sing between the gusts.
        (34, dict(gusts=3, low=240, high=430, creaks=0, singers=((1480, 3, 20, 2.3), (1245, 7, 26, 5.7)))),
        # Rocky: stones run down a slope somewhere.
        (31, dict(gusts=4, creaks=1, falls=4)),
    ]),
    "wind_canyon": (-43, wind_canyon, [
        (30, {}), (34, dict(pipes=(294, 440), falls=1, drips=9)), (27, dict(pipes=(220, 330), falls=5)),
    ]),
    "wind_glass": (-43, wind_glass, [
        (29, dict(notes=(1175, 1397, 1760, 2093, 2349), chimes=5)), (34, dict(notes=(880, 1175, 1319, 1760), chimes=4, gusts=4)),
    ]),
    "wind_sea": (-43, wind_sea, [(27, dict(bubbles=14)), (32, dict(bubbles=9, groans=4))]),
    "wind_fungus": (-43, wind_fungus, [
        (30, dict(singers=((1480, 3, 22, 1.1), (1760, 4, 26, 1.7), (1245, 9, 30, 4.3)), croaks=4, drips=8)),
        (35, dict(singers=((1110, 2, 14, 1.9), (1660, 5, 28, 2.6)), croaks=9, drips=12)),
    ]),
    "wind_ice": (-43, wind_ice, [(29, dict(drips=10, cracks=2, low=520, high=1050)), (34, dict(drips=5, cracks=5, low=420, high=820))]),
    "wind_ruin": (-43, wind_ruin, [(31, dict(creaks=5, drips=8, pipes=(185, 277))), (37, dict(creaks=3, drips=14, pipes=(220, 294)))]),
    "pad_hum": (-38, (pad_hum, pad_hum_warm, pad_hum_pumps), [(14, {}), (16, {}), (12, {})]),
    "pad_hum_hurt": (-37, pad_hum_hurt, [(9, {}), (13, dict(sagging=0.7, creaks=3, rattling=0.45))]),
    "work_gather": (-38, work_gather, [
        (8, {}), (11, dict(rate=8, pitch=128, turns=1)), (13, dict(rate=14, pitch=175, turns=2)),
    ]),
    "work_repair": (-38, work_repair, [
        (8, {}), (11, dict(base=110, arm_pitch=275, swing=60, swings=2)), (13, dict(base=87, arm_pitch=410, swing=140)),
    ]),
    "shield_hum": (-39, shield_hum, [
        # On the notes that shield_ready ends on.
        (10, dict(notes=((165, 0.6, 0.3), (330, 1, 0.4), (495, 0.6, 0.7), (660, 0.2, 0.5)))),
        (13, dict(notes=((165, 0.7, 0.4), (330, 1, 0.3), (660, 0.4, 0.6), (990, 0.12, 0.9)))),
    ]),
    "slag_hot": (-40, slag_hot, [(11, dict(pops=6)), (14, dict(pops=3)), (17, dict(pops=9))]),
}
# Far sounds count the loudest moment instead.
FAR = {
    "far_creak": (-33, far_creak, 4),
    "far_whistle": (-34, far_whistle, 3),
    "far_cable": (-35, far_cable, 4),
    "far_stones": (-34, far_stones, 3),
    "far_shards": (-36, far_shards, 3),
    "far_bubbles": (-34, far_bubbles, 3),
    "far_croaks": (-35, far_croaks, 3),
    "far_ice": (-35, far_ice, 3),
}
# No sound may be more like static than this, in dB, where white noise is about -2.5.
MOST_HISS = -25


def average(sides: np.ndarray) -> float:
    """The average loudness in dB of what a phone speaker can play."""
    heard = np.stack([band(np.tile(side, 2), 250)[len(side):] for side in sides])
    return 10 * np.log10(np.mean(heard**2))


def hiss(side: np.ndarray) -> float:
    """How much a sound is like static, in dB: how evenly it fills the pitches between 250 and
    8000 Hz, half of the time or more. White noise fills them all."""
    size = 4096
    frames = np.stack([side[at:at + size] for at in range(0, len(side) - size, size // 2)]) * np.hanning(size)
    freqs = np.fft.rfftfreq(size, 1 / RATE)
    power = np.abs(np.fft.rfft(frames))[:, (freqs > 250) & (freqs < 8000)] ** 2 + 1e-16
    return 10 * np.log10(np.median(np.exp(np.mean(np.log(power), axis=1)) / np.mean(power, axis=1)))


def make(name: str, version: int) -> np.ndarray:
    # Its own seed for each file, so that changing one sound leaves the others alone.
    seed = zlib.crc32(name.encode())
    rng = np.random.default_rng(seed if version == 1 else [seed, version])
    if name in FAR:
        level, maker, _ = FAR[name]
        sides = np.atleast_2d(fade(maker(rng), 0.05, 0.3))
        sides = sides * 10 ** ((level - loudness(sides[0])) / 20)
    else:
        level, maker, versions = LOOPS[name]
        length, settings = versions[version - 1]
        if isinstance(maker, tuple):
            maker = maker[version - 1]
        sides = np.atleast_2d(maker(rng, length, **settings))
        sides = sides * 10 ** ((level - average(sides)) / 20)
    static = max(hiss(side) for side in sides)
    if static > MOST_HISS:
        raise ValueError(f"{name}_{version} sounds like static: {static:.1f} dB")
    return 0.89 * np.tanh(sides / 0.89)


def save(name: str, version: int) -> str:
    sides = make(name, version)
    samples = np.round(sides.T * 32767).astype("<i2").tobytes()
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "s16le", "-ar", str(RATE), "-ac", str(len(sides)), "-i", "-",
         "-c:a", "libvorbis", "-q:a", "2", "-map_metadata", "-1", "-fflags", "+bitexact",
         "-flags:a", "+bitexact", str(OUT / f"{name}_{version}.ogg")],
        input=samples, check=True)
    return f"{name}_{version}"


def main(names: list[str]) -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    files = [(name, version + 1) for name in names or [*LOOPS, *FAR]
             for version in range(FAR[name][2] if name in FAR else len(LOOPS[name][2]))]
    with ProcessPoolExecutor() as pool:
        for made in pool.map(save, *zip(*files)):
            print(made)


if __name__ == "__main__":
    main(sys.argv[1:])
