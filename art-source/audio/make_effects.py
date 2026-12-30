#!/usr/bin/env python3
"""Make the few sound effects that still come from code. prepare_effects.py makes the others.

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


def metal_gathered(rng):
    """Only a part of rare_metal_gathered now."""
    base = rng.uniform(900, 1300)
    clink = struck(0.25, [(base, 1, 30), (base * 1.83, 0.7, 38), (base * 2.94, 0.4, 50)])
    return place([(0, 1, clink), (rng.uniform(0.06, 0.1), 0.5, clink)], 0.3)


def rare_metal_gathered(rng):
    base = rng.uniform(1450, 1700)
    chime = struck(0.5, [(base, 1, 11), (base * 1.5, 0.7, 13), (base * 2.76, 0.3, 20)])
    return place([(0, 0.6, metal_gathered(rng)), (0.07, 1, chime)], 0.6)


# How loud each sound is, in dB, and how many versions it has. Sounds that repeat every
# second are the quietest. An entry's third item is passed to the function.
EFFECTS = {
    "slag_landed_small": (-17, 3, slag_landed, 1),
    "slag_landed_medium": (-14, 3, slag_landed, 2),
    "rare_metal_gathered": (-28, 4, rare_metal_gathered),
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
