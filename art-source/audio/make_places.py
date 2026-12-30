#!/usr/bin/env python3
"""Make the background loops of places in game/audio/places/ from code.

Every loop is a circle: what runs past the end comes back at the start, so it never clicks.

Run: python3 art-source/audio/make_places.py [name ...]
Needs numpy, and ffmpeg with libvorbis.
"""

import subprocess
import sys
import zlib
from pathlib import Path

import numpy as np

from synth import RATE, band, decay, drive, fade, glide, room, seconds, struck, times, tone

OUT = Path(__file__).resolve().parents[2] / "game" / "audio" / "places"
WIND_LENGTH = 24
PLACE_LENGTH = 8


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


# Wind: stereo, and heard everywhere.

def wind_open(rng):
    """Wide, empty land: gusts that cross from side to side, and dust carried with them."""
    gust = drift(rng, WIND_LENGTH, 0.18)
    sides = []
    for _ in range(2):
        own = 0.7 * gust + 0.3 * drift(rng, WIND_LENGTH, 0.3)
        body = noise(rng, WIND_LENGTH, 140, 520) * (0.35 + 0.65 * own)
        dust = noise(rng, WIND_LENGTH, 2200, 6500) * own**3
        moan = sum(noise(rng, WIND_LENGTH, f * 0.97, f * 1.03, 3) * drift(rng, WIND_LENGTH, 0.25) ** 2 * own
                   for f in (430, 590, 810))
        sides.append(body + 0.1 * dust + 0.22 * moan)
    return np.stack(sides)


def wind_canyon(rng):
    """Between rock walls: a hollow, steadier tone, and small stones whose fall echoes back."""
    breath = drift(rng, WIND_LENGTH, 0.12)
    stones = []
    for start in (3.1, 9.4, 14.2, 20.3):
        for bounce in range(rng.integers(2, 5)):
            pitch = rng.uniform(900, 1700)
            click = band(rng.standard_normal(seconds(0.05)), 600, 3500) * decay(0.05, 90)
            knock = click + 0.4 * struck(0.05, [(pitch, 1, 80)])
            stones.append((start + bounce * 0.21 + rng.uniform(0, 0.05), 0.75**bounce, fade(knock)))
    sides = []
    for side in range(2):
        pipes = sum(noise(rng, WIND_LENGTH, f * 0.96, f * 1.04, 3) * level * (0.4 + 0.6 * drift(rng, WIND_LENGTH, 0.2))
                    for f, level in ((262, 1), (392, 0.7), (530, 0.4)))
        air = noise(rng, WIND_LENGTH, 120, 380)
        # The walls answer three times, from one side and then the other.
        echoes = [(at + delay + 0.05 * ((side + number) % 2), level * loud * (1 if (side + number) % 2 else 0.5), stone)
                  for at, loud, stone in stones
                  for number, (delay, level) in enumerate(((0, 1), (0.55, 0.5), (1.15, 0.28), (1.8, 0.14)))]
        dry = (0.55 * pipes + 0.5 * air) * (0.5 + 0.5 * breath) + 2.2 * around(echoes, WIND_LENGTH)
        sides.append(room(dry, rng, 0.8, 3.0, 2200, wrap=True))
    return np.stack(sides)


# The pad: a hum on D, the note the music is built on.

def hum(wobble=0.0):
    """Machines under the deck. The overtones are what a phone speaker plays."""
    out = np.zeros(seconds(PLACE_LENGTH))
    for harmonic, level in ((1, 0.8), (2, 1), (3, 0.5), (4, 0.6), (6, 0.3), (8, 0.16)):
        for shift, part in ((0, 1), (0.375, 0.5)):
            pitch = whole(73.4 * harmonic, PLACE_LENGTH) + shift
            out += level * part * np.sin(2 * np.pi * pitch * times(PLACE_LENGTH) + harmonic * wobble)
    return out / np.sqrt(np.mean(out**2))


def pad_hum(rng):
    fans = noise(rng, PLACE_LENGTH, 350, 1400) * (1 + 0.25 * np.sin(2 * np.pi * 1.5 * times(PLACE_LENGTH)))
    return hum() + 0.3 * fans


def pad_hum_hurt(rng):
    """The same machines struggling: the hum sags and wavers, a plate rattles, and wires spark."""
    sag = drift(rng, PLACE_LENGTH, 1.2)
    strained = drive(hum(0.8 * noise(rng, PLACE_LENGTH, high=3)) * (0.35 + 0.65 * sag), 1.6)
    rattle = around([(n / 18, rng.uniform(0.2, 1), struck(0.05, [(412, 1, 70), (683, 0.7, 90), (1130, 0.4, 110)]))
                     for n in range(PLACE_LENGTH * 18)], PLACE_LENGTH)
    sparks = []
    for start in rng.uniform(0, PLACE_LENGTH, 7):
        length = rng.uniform(0.08, 0.3)
        crackle = band(rng.standard_normal(seconds(length)), 1800, 7000)
        crackle *= np.repeat(rng.random(40) > 0.5, seconds(length) // 40 + 1)[: seconds(length)]
        sparks.append((start, rng.uniform(0.3, 1), fade(crackle * decay(length, 6), 0.001, 0.02)))
    return strained + 0.9 * rattle * (1 - sag) + 0.7 * around(sparks, PLACE_LENGTH)


# Work sites: only the steady part, with no separate hits. The clink or ratchet that
# game_sound.gd plays each second sits on top.

def motor(rng, rate, pitch):
    """A small engine that fires `rate` times a second."""
    count = round(rate * PLACE_LENGTH)
    parts = []
    for number in range(count):
        thud = tone(glide(pitch * 1.6, pitch, 0.09, 40), 0.09, (1, 0.7, 0.4, 0.2)) * decay(0.09, 38)
        parts.append((number * PLACE_LENGTH / count, rng.uniform(0.75, 1), fade(thud, 0.003, 0.02)))
    return around(parts, PLACE_LENGTH)


def work_gather(rng):
    """Digging metal out of slag: a labouring engine, and a drum that grinds and turns."""
    grind = noise(rng, PLACE_LENGTH, 220, 700) * (1 + 0.35 * np.sin(2 * np.pi * 3 * times(PLACE_LENGTH)))
    grind *= 0.6 + 0.4 * drift(rng, PLACE_LENGTH, 0.4)
    return room(motor(rng, 11, 150) + 0.16 * grind, rng, 0.12, 0.4, 1500, wrap=True)


def work_repair(rng):
    """Mending: a smooth generator, and a powered arm that slowly speeds up and slows down."""
    t = times(PLACE_LENGTH)
    steady = sum(level * np.sin(2 * np.pi * whole(f, PLACE_LENGTH) * t)
                 for f, level in ((98, 1), (196, 0.8), (294, 0.5), (392, 0.25)))
    # The pitch swings around its middle and ends where it began, so the arm loops too.
    turn = 2 * np.pi * whole(340, PLACE_LENGTH) * t + 90 * np.sin(2 * np.pi * t / PLACE_LENGTH)
    arm = sum(level * np.sin(number * turn) for number, level in ((1, 1), (2, 0.4), (3, 0.2)))
    arm *= 0.55 + 0.45 * np.sin(2 * np.pi * 2 * t / PLACE_LENGTH)
    return room(steady + 0.4 * arm + 0.12 * noise(rng, PLACE_LENGTH, 400, 1200), rng, 0.12, 0.4, 1500, wrap=True)


# How loud each loop is on average, in dB, counting only what a phone speaker can play. The
# calm music measures -28 this way. The pad and work sites are this loud only close by.
PLACES = {
    "wind_open": (-37, wind_open),
    "wind_canyon": (-37, wind_canyon),
    "pad_hum": (-38, pad_hum),
    "pad_hum_hurt": (-37, pad_hum_hurt),
    "work_gather": (-38, work_gather),
    "work_repair": (-38, work_repair),
}


def average(sides: np.ndarray) -> float:
    """The average loudness in dB of what a phone speaker can play."""
    heard = np.stack([band(np.tile(side, 2), 250)[len(side):] for side in sides])
    return 10 * np.log10(np.mean(heard**2))


def make(name: str) -> np.ndarray:
    level, maker = PLACES[name]
    sides = np.atleast_2d(maker(np.random.default_rng(zlib.crc32(name.encode()))))
    sides = sides * 10 ** ((level - average(sides)) / 20)
    return 0.89 * np.tanh(sides / 0.89)


def main(names: list[str]) -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name in names or PLACES:
        sides = make(name)
        samples = np.round(sides.T * 32767).astype("<i2").tobytes()
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "s16le", "-ar", str(RATE), "-ac", str(len(sides)), "-i", "-",
             "-c:a", "libvorbis", "-q:a", "2", "-map_metadata", "-1", "-fflags", "+bitexact",
             "-flags:a", "+bitexact", str(OUT / f"{name}.ogg")],
            input=samples, check=True)
        print(name)


if __name__ == "__main__":
    main(sys.argv[1:])
