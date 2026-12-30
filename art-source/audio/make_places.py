#!/usr/bin/env python3
"""Make the background sounds of places in game/audio/places/ from code.

Most are loops, and every loop is a circle: what runs past the end comes back at the start, so
it never clicks. Each sound has several versions, which end in _1, _2 and so on.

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


def narrow(rng, length: float, pitch: float, width: float = 0.03) -> np.ndarray:
    """Noise so narrow that it sings at one pitch."""
    return noise(rng, length, pitch * (1 - width), pitch * (1 + width), 3)


def scatter(rng, length: float, count: int, make) -> np.ndarray:
    """Many small sounds at random moments. `make` returns one of them."""
    return around([(rng.uniform(0, length), rng.uniform(0.2, 1), make()) for _ in range(count)], length)


# Wind: stereo, and heard everywhere. Each kind of land has its own.

def wind(rng, length, body=(140, 520), moans=(430, 590, 810), moan=0.22, dust=0.1, gusts=0.18, still=0.35):
    """Wide, empty land: gusts that cross from side to side, and dust carried with them.
    `still` is how much wind is left between two gusts."""
    gust = drift(rng, length, gusts)
    sides = []
    for _ in range(2):
        own = 0.7 * gust + 0.3 * drift(rng, length, 0.3)
        air = noise(rng, length, *body) * (still + (1 - still) * own)
        grains = noise(rng, length, 2200, 6500) * own**3
        sung = sum(narrow(rng, length, f) * drift(rng, length, 0.25) ** 2 * own for f in moans)
        sides.append(air + dust * grains + moan * sung)
    return np.stack(sides)


def wind_canyon(rng, length, pipe_tones=((262, 1), (392, 0.7), (530, 0.4)), falls=(3.1, 9.4, 14.2, 20.3), airy=0.5):
    """Between rock walls: a hollow, steadier tone, and small stones whose fall echoes back."""
    breath = drift(rng, length, 0.12)
    stones = []
    for start in falls:
        for bounce in range(rng.integers(2, 5)):
            pitch = rng.uniform(900, 1700)
            click = band(rng.standard_normal(seconds(0.05)), 600, 3500) * decay(0.05, 90)
            knock = click + 0.4 * struck(0.05, [(pitch, 1, 80)])
            stones.append((start + bounce * 0.21 + rng.uniform(0, 0.05), 0.75**bounce, fade(knock)))
    sides = []
    for side in range(2):
        pipes = sum(narrow(rng, length, f, 0.04) * level * (0.4 + 0.6 * drift(rng, length, 0.2)) for f, level in pipe_tones)
        air = noise(rng, length, 120, 380)
        # The walls answer three times, from one side and then the other.
        echoes = [(at + delay + 0.05 * ((side + number) % 2), level * loud * (1 if (side + number) % 2 else 0.5), stone)
                  for at, loud, stone in stones
                  for number, (delay, level) in enumerate(((0, 1), (0.55, 0.5), (1.15, 0.28), (1.8, 0.14)))]
        dry = (0.55 * pipes + airy * air) * (0.5 + 0.5 * breath) + 2.2 * around(echoes, length)
        sides.append(room(dry, rng, 0.8, 3.0, 2200, wrap=True))
    return np.stack(sides)


def wind_glass(rng, length, notes):
    """A glass desert: thin, bright air that makes the ground ring, and grains that tinkle."""
    air = wind(rng, length, (260, 1100), (), 0, 0.06, 0.15, 0.45)
    sides = []
    for side in air:
        ring = sum(narrow(rng, length, f, 0.004) * drift(rng, length, 0.2) ** 3 for f in notes)
        grains = scatter(rng, length, int(6 * length), lambda: fade(struck(0.12, [(rng.uniform(2500, 5200), 1, 45)])))
        sides.append(room(side + 0.3 * ring + 0.09 * grains, rng, 0.5, 2.0, 5000, wrap=True))
    return np.stack(sides)


def bubble(rng, low=170, high=420):
    """Thick liquid: a blip that rises as the bubble opens."""
    start = rng.uniform(low, high)
    length = rng.uniform(0.09, 0.2)
    return fade(tone(np.linspace(start, start * 1.7, seconds(length)), length, (1, 0.3)) * decay(length, 14), 0.01, 0.03)


def wind_sea(rng, length, bubbles):
    """A sea of slag: a slow, hot rumble, crust that hisses, and thick bubbles."""
    air = wind(rng, length, (110, 340), (), 0, 0, 0.1, 0.6)
    sides = []
    for side in air:
        hiss = noise(rng, length, 1200, 3500) * drift(rng, length, 0.4) ** 3
        thick = scatter(rng, length, int(bubbles * length), lambda: bubble(rng))
        sides.append(room(side + 0.12 * hiss + 0.9 * thick, rng, 0.4, 1.2, 1600, wrap=True))
    return np.stack(sides)


def wind_fungus(rng, length, breaths, notes):
    """A fungus forest: soft, close and warm. It breathes slowly, and spores patter on the caps."""
    t = times(length)
    breath = 0.55 + 0.45 * np.sin(2 * np.pi * breaths * t / length)
    sides = []
    for side in range(2):
        air = noise(rng, length, 120, 420) * breath
        sung = sum(narrow(rng, length, f, 0.01) * drift(rng, length, 0.15) for f in notes)
        patter = scatter(rng, length, int(7 * length), lambda: fade(tone(rng.uniform(380, 820), 0.05) * decay(0.05, 80)))
        sides.append(room(air + 0.25 * sung + 0.45 * patter, rng, 0.35, 0.9, 1400, wrap=True))
    return np.stack(sides)


def wind_ice(rng, length, body, notes):
    """Polar ice: high, dry wind, snow that hisses over the ground, and a faint clear note."""
    air = wind(rng, length, body, (), 0, 0.3, 0.2, 0.3)
    return np.stack([side + sum(0.16 * narrow(rng, length, f, 0.01) * drift(rng, length, 0.2) ** 2 for f in notes)
                     for side in air])


def wind_ruin(rng, length, pipe_tones, sheets):
    """Ruined megastructures: wind in huge pipes, and a loose sheet of metal that shivers."""
    hollow = wind_canyon(rng, length, pipe_tones, (), 0.35)
    shiver = np.zeros(seconds(length))
    for start in rng.uniform(0, length, sheets):
        count = rng.integers(8, 16)
        taps = [(start + n / 13, np.sin(np.pi * (n + 1) / (count + 1)),
                 fade(struck(0.09, [(517, 1, 40), (871, 0.6, 55), (1390, 0.3, 70)]))) for n in range(count)]
        shiver += around(taps, length)
    shiver = room(shiver, rng, 0.8, 2.0, 1800, wrap=True)
    return hollow + 0.22 * np.stack([shiver, np.roll(shiver, seconds(0.02)) * 0.6])


# The pad: a hum on D, the note the music is built on.

def hum(length, wobble=0.0, harmonics=((1, 0.8), (2, 1), (3, 0.5), (4, 0.6), (6, 0.3), (8, 0.16))):
    """Machines under the deck. The overtones are what a phone speaker plays."""
    out = np.zeros(seconds(length))
    for harmonic, level in harmonics:
        for shift, part in ((0, 1), (3 / length, 0.5)):
            pitch = whole(73.4 * harmonic, length) + shift
            out += level * part * np.sin(2 * np.pi * pitch * times(length) + harmonic * wobble)
    return out / np.sqrt(np.mean(out**2))


def pad_hum(rng, length):
    fans = noise(rng, length, 350, 1400) * (1 + 0.25 * np.sin(2 * np.pi * 1.5 * times(length)))
    return hum(length) + 0.3 * fans


def pad_hum_warm(rng, length):
    """The pad at ease: softer machines, and a slow glow of open fifths above them."""
    glow = sum(np.sin(2 * np.pi * whole(f, length) * times(length)) * (0.4 + 0.6 * drift(rng, length, 0.2))
               for f in (293.7, 440, 587.3, 659.3))
    return hum(length, 0, ((1, 0.8), (2, 1), (4, 0.35))) + 0.25 * glow + 0.12 * noise(rng, length, 250, 800)


def pad_hum_pumps(rng, length):
    """The pad busy: pumps that push slowly, one after the other."""
    push = sum(level * np.maximum(np.sin(2 * np.pi * (whole(0.75, length) * times(length) + turn)), 0) ** 3
               for turn, level in ((0, 1), (0.5, 0.6)))
    return hum(length) + 0.5 * noise(rng, length, 280, 900) * push


def pad_hum_hurt(rng, length, sagging=1.2, sparks=7, rattling=0.9):
    """The same machines struggling: the hum sags and wavers, a plate rattles, and wires spark."""
    sag = drift(rng, length, sagging)
    strained = drive(hum(length, 0.8 * noise(rng, length, high=3)) * (0.35 + 0.65 * sag), 1.6)
    rattle = around([(n / 18, rng.uniform(0.2, 1), struck(0.05, [(412, 1, 70), (683, 0.7, 90), (1130, 0.4, 110)]))
                     for n in range(length * 18)], length)
    parts = []
    for start in rng.uniform(0, length, sparks):
        size = rng.uniform(0.08, 0.3)
        crackle = band(rng.standard_normal(seconds(size)), 1800, 7000)
        crackle *= np.repeat(rng.random(40) > 0.5, seconds(size) // 40 + 1)[: seconds(size)]
        parts.append((start, rng.uniform(0.3, 1), fade(crackle * decay(size, 6), 0.001, 0.02)))
    return strained + rattling * rattle * (1 - sag) + 0.7 * around(parts, length)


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


def work_gather(rng, length, rate=11, pitch=150, turns=3, grinding=0.16):
    """Digging metal out of slag: a labouring engine, and a drum that grinds and turns."""
    grind = noise(rng, length, 220, 700) * (1 + 0.35 * np.sin(2 * np.pi * turns * times(length)))
    grind *= 0.6 + 0.4 * drift(rng, length, 0.4)
    return room(motor(rng, length, rate, pitch) + grinding * grind, rng, 0.12, 0.4, 1500, wrap=True)


def work_repair(rng, length, base=98, arm_pitch=340, swing=90, swings=1):
    """Mending: a smooth generator, and a powered arm that slowly speeds up and slows down."""
    t = times(length)
    steady = sum(level * np.sin(2 * np.pi * whole(base * n, length) * t) for n, level in ((1, 1), (2, 0.8), (3, 0.5), (4, 0.25)))
    # The pitch swings around its middle and ends where it began, so the arm loops too.
    turn = 2 * np.pi * whole(arm_pitch, length) * t + swing * np.sin(2 * np.pi * swings * t / length)
    arm = sum(level * np.sin(number * turn) for number, level in ((1, 1), (2, 0.4), (3, 0.2)))
    arm *= 0.55 + 0.45 * np.sin(2 * np.pi * 2 * t / length)
    return room(steady + 0.4 * arm + 0.12 * noise(rng, length, 400, 1200), rng, 0.12, 0.4, 1500, wrap=True)


# Things that stand on the map.

def shield_hum(rng, length, notes):
    """A working shield: smooth and glassy, like the sounds of its events, but barely there."""
    t = times(length)
    glass = sum(level * np.sin(2 * np.pi * whole(f, length) * t + 0.6 * np.sin(2 * np.pi * whole(turn, length) * t))
                for f, level, turn in notes)
    return glass * (0.75 + 0.25 * np.sin(2 * np.pi * whole(0.3, length) * t)) + 0.08 * noise(rng, length, 1500, 4000)


def slag_hot(rng, length, crackles):
    """Metal that is still hot: a low sizzle, and a crust that crackles as it shrinks."""
    sizzle = noise(rng, length, 500, 2200) * (0.6 + 0.4 * drift(rng, length, 0.8))
    crust = scatter(rng, length, int(crackles * length),
                    lambda: fade(band(rng.standard_normal(seconds(0.012)), 700, 3200) * decay(0.012, 250), 0.0005, 0.004))
    return sizzle + 1.3 * crust


# Far away: single sounds, now and then, that say the land is wide. None is a thud, a horn, a
# voice or a clear struck note, because those mean that something happened.

def far(rng, signal, high=1700, tail=2.6):
    """Take a sound a long way off: dull, soft at the start, and mostly echo."""
    wide = np.concatenate([signal, np.zeros(seconds(tail))])
    return band(0.35 * wide + room(wide, rng, 1.6, tail, high), 120, high)


def far_creak(rng):
    """Old wreckage that leans in the wind."""
    length = rng.uniform(1.0, 1.9)
    curve = rng.uniform(55, 80) * (1 + 0.35 * np.sin(np.linspace(0, rng.uniform(2, 5), seconds(length))))
    groan = saw(curve, length, 40)
    body = sum(band(groan, f * 0.93, f * 1.07, 3) for f in rng.uniform(260, 950, 3))
    return far(rng, body * np.sin(np.pi * times(length) / length) ** 1.5)


def far_sand(rng):
    """A sheet of dust that blows past."""
    length = rng.uniform(2.2, 3.4)
    sheet = band(rng.standard_normal(seconds(length)), 700, 3600) * np.sin(np.pi * times(length) / length) ** 2
    return far(rng, sheet, 3200, 1.2)


def far_cable(rng):
    """A long cable that starts to sing in a gust, and stops."""
    length = rng.uniform(2.4, 3.6)
    pitch = rng.choice([220, 293.7, 330, 440])
    sway = pitch * (1 + 0.012 * np.sin(2 * np.pi * rng.uniform(0.5, 1) * times(length)))
    return far(rng, tone(sway, length, (1, 0.5, 0.35, 0.2)) * np.sin(np.pi * times(length) / length) ** 2, 1500)


def far_stones(rng):
    """Loose stones that run down a slope."""
    parts, at = [], 0.0
    for number in range(rng.integers(7, 14)):
        at += rng.exponential(0.13)
        stone = band(rng.standard_normal(seconds(0.05)), rng.uniform(400, 800), 2600) * decay(0.05, 80)
        parts.append((at, rng.uniform(0.2, 0.7), fade(stone, 0.004)))
    return far(rng, around(parts, at + 0.4), 2200)


def far_shards(rng):
    """Thin shards of glass that slide down a dune. Too many and too short to hear as notes."""
    parts = [(rng.triangular(0, 0.5, 1.9), rng.uniform(0.1, 0.6),
              fade(struck(0.1, [(rng.uniform(1700, 4200), 1, 55)]), 0.004)) for _ in range(45)]
    return far(rng, around(parts, 2.1), 4200)


def far_bubbles(rng):
    """The slag sea turns over somewhere."""
    parts = [(rng.uniform(0, 1.8), rng.uniform(0.3, 1), bubble(rng, 200, 520)) for _ in range(14)]
    return far(rng, around(parts, 2.3), 1500, 1.4)


def far_drips(rng):
    """Water that falls from a high cap into a pool."""
    parts, at = [], 0.0
    for number in range(rng.integers(3, 6)):
        pitch = rng.uniform(520, 900)
        parts.append((at, rng.uniform(0.4, 1), fade(tone(np.linspace(pitch, pitch * 1.35, seconds(0.12)), 0.12) * decay(0.12, 30), 0.004)))
        at += rng.uniform(0.25, 0.7)
    return far(rng, around(parts, at + 0.2), 2400, 1.8)


def far_ice(rng):
    """Ice that tightens in the cold: quick, falling chirps that run along the sheet."""
    parts, at = [], 0.0
    for number in range(rng.integers(2, 5)):
        chirp = tone(glide(rng.uniform(1500, 2400), rng.uniform(260, 420), 0.35, 16), 0.35) * decay(0.35, 9)
        parts.append((at, rng.uniform(0.3, 0.8), fade(chirp, 0.01)))
        at += rng.uniform(0.2, 0.6)
    return far(rng, around(parts, at + 0.4), 2800)


# Every sound: its loudness in dB, and one entry for each version with the length of its loop in
# seconds and its settings. Loops count the average of what a phone speaker can play, where the
# calm music measures -28. Those with a place on the map are this loud only close by.
LOOPS = {
    "wind_open": (-37, wind, [
        (24, {}),
        # Warm and slow, with less of the lonely tone.
        (31, dict(body=(120, 400), moans=(294, 440), moan=0.14, dust=0.03, gusts=0.1, still=0.55)),
        # Restless and dusty, with no tone at all.
        (27, dict(body=(190, 800), moans=(), dust=0.3, gusts=0.3, still=0.25)),
        # Still, with something thin that sings far off.
        (29, dict(body=(130, 460), moans=(587, 659, 880), moan=0.12, dust=0.04, gusts=0.12, still=0.5)),
    ]),
    "wind_canyon": (-37, wind_canyon, [
        (24, {}),
        (31, dict(pipe_tones=((294, 1), (440, 0.6), (587, 0.25)), falls=(6.2, 19.5))),
        (27, dict(pipe_tones=((220, 1), (330, 0.8), (495, 0.3)), falls=(), airy=0.8)),
    ]),
    "wind_glass": (-37, wind_glass, [(26, dict(notes=(1175, 1760, 2349))), (31, dict(notes=(880, 1319, 1976)))]),
    "wind_sea": (-37, wind_sea, [(25, dict(bubbles=2.5)), (30, dict(bubbles=1.2))]),
    "wind_fungus": (-37, wind_fungus, [(28, dict(breaths=4, notes=(294, 440))), (33, dict(breaths=3, notes=(330, 494, 587)))]),
    "wind_ice": (-37, wind_ice, [(26, dict(body=(420, 1900), notes=(1175, 1568))), (31, dict(body=(300, 1300), notes=(880, 1319)))]),
    "wind_ruin": (-37, wind_ruin, [
        (27, dict(pipe_tones=((185, 1), (277, 0.8), (415, 0.5), (622, 0.2)), sheets=2)),
        (32, dict(pipe_tones=((220, 1), (294, 0.7), (440, 0.4)), sheets=1)),
    ]),
    "pad_hum": (-38, (pad_hum, pad_hum_warm, pad_hum_pumps), [(8, {}), (16, {}), (12, {})]),
    "pad_hum_hurt": (-37, pad_hum_hurt, [(8, {}), (13, dict(sagging=0.7, sparks=16, rattling=0.5))]),
    "work_gather": (-38, work_gather, [
        (8, {}), (11, dict(rate=8, pitch=128, turns=2)), (13, dict(rate=14, pitch=175, turns=5, grinding=0.24)),
    ]),
    "work_repair": (-38, work_repair, [
        (8, {}), (11, dict(base=110, arm_pitch=275, swing=60, swings=2)), (13, dict(base=87, arm_pitch=410, swing=140)),
    ]),
    "shield_hum": (-39, shield_hum, [
        # On the notes that shield_ready ends on.
        (10, dict(notes=((165, 0.6, 0.3), (330, 1, 0.4), (495, 0.6, 0.7), (660, 0.2, 0.5)))),
        (13, dict(notes=((165, 0.7, 0.4), (330, 1, 0.3), (660, 0.4, 0.6), (990, 0.12, 0.9)))),
    ]),
    "slag_hot": (-39, slag_hot, [(9, dict(crackles=9)), (12, dict(crackles=5)), (14, dict(crackles=13))]),
}
# Far sounds count the loudest moment instead.
FAR = {
    "far_creak": (-33, far_creak, 4),
    "far_sand": (-34, far_sand, 3),
    "far_cable": (-35, far_cable, 4),
    "far_stones": (-34, far_stones, 3),
    "far_shards": (-36, far_shards, 3),
    "far_bubbles": (-34, far_bubbles, 3),
    "far_drips": (-35, far_drips, 3),
    "far_ice": (-35, far_ice, 3),
}


def average(sides: np.ndarray) -> float:
    """The average loudness in dB of what a phone speaker can play."""
    heard = np.stack([band(np.tile(side, 2), 250)[len(side):] for side in sides])
    return 10 * np.log10(np.mean(heard**2))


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
