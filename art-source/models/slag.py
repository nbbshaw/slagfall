"""Lumps of slag that fell from the sky, one shape at four heats.

The game enlarges them, so they are small here: about 1 m from the middle to the edge. The hot part stays large and
plain, because its colour tells players how hot a lump is.
"""

import math
from collections.abc import Callable

import bmesh
from kit import SURFACE, Model
from mathutils import Matrix

# The colour inside, from cold to just landed. Only a hot one glows.
HEATS = ("SLAG_COLD", "SLAG_DULL", "SLAG", "SLAG_CORE")
PIECES = 9


def crust(m: Model, step: int) -> None:
    """One jagged piece of the crust. It leans on the hot middle, and wide cracks part it from its neighbours."""
    def rough(seed: float) -> float:
        return math.sin(step * 2.7 + seed)

    middle = (step + 0.18 * rough(0.4)) * 2 * math.pi / PIECES
    half = math.pi / PIECES * (0.74 + 0.1 * rough(1.7))
    high = 0.56 + 0.2 * rough(3.1)
    part = bmesh.new()
    rings = []
    for z, inner, outer, wide in ((-0.25, 0.6, 1.02, 1), (high * 0.45, 0.62, 0.98 + 0.05 * rough(5), 0.95), (high, 0.52, 0.74 + 0.06 * rough(2), 0.7)):
        ring = []
        for radius, side in ((inner, -1), (outer, -0.8), (outer * 1.03, 0.15), (outer * 0.95, 0.85), (inner, 1)):
            turn = middle + half * wide * side
            lump = 0.1 * math.sin(step * 4.1 + side * 5 + z * 7) if z > 0 else 0
            ring.append(part.verts.new((radius * math.cos(turn), radius * math.sin(turn), z + lump)))
        rings.append(ring)
    part.faces.new(rings[-1])
    for low, up in zip(rings, rings[1:]):
        for a in range(5):
            b = (a + 1) % 5
            part.faces.new([low[a], low[b], up[b], up[a]])
    m.add(part, "ASH_DARK", Matrix.Identity(4), bevel=0.035)


def lump(heat: int) -> Callable[[], Model]:
    """A function that build.py can call for one heat. The numbers are those of the game's heat steps."""
    def maker() -> Model:
        colour = HEATS[heat]
        m = Model(f"lump_{heat}", "slag", 1000, (colour,) if heat else (), grain=3)
        m.lathe([(0.8, -0.25), (0.86, 0.12), (0.72, 0.42), (0.4, 0.55), (0, 0.6)], (0, 0, 0), colour, sides=11)
        m.surface = SURFACE["ASH"]
        for step in range(PIECES):
            crust(m, step)
        return m

    maker.__name__ = f"lump_{heat}"
    return maker


MODELS = [lump(heat) for heat in range(4)]
