"""Belts, pipes and roads, one tile each, and the goods that move along them.

A piece runs along the way it faces, from its back edge to its front edge.
"""

from kit import Model

TILE = 4.0
BED = 0.55
WIDE = 1.9


def belt_straight() -> Model:
    m = Model("belt_straight", "supply", 100)
    # The bed and its rails stand on two feet that reach below the ground.
    m.box((WIDE, TILE, 0.25), (0, 0, BED - 0.25), "HULL_DARK", top="ASH_DARK")
    for side in (-1, 1):
        m.box((0.22, TILE, 0.5), (side * (WIDE / 2 + 0.11), 0, BED - 0.25), "HULL")
    for y in (-1, 1):
        m.box((WIDE - 0.3, 0.35, 2.0), (0, y, BED - 2.2), "HULL")
        # Arrows show which way the belt runs.
        m.slab([(-0.7, y + 0.35), (0, y - 0.35), (0.7, y + 0.35), (0.7, y + 0.65), (0, y - 0.05), (-0.7, y + 0.65)],
               0.03, (0, 0, BED), "HULL_DARK", along="z")
    return m


def load_metal() -> Model:
    """A stack of bars, as in the metal icon."""
    m = Model("load_metal", "supply", 100)
    bar = [(-0.36, 0), (0.36, 0), (0.24, 0.34), (-0.24, 0.34)]
    for x, z in ((-0.38, 0), (0.38, 0), (0, 0.34)):
        m.slab([(x + a, z + b) for a, b in bar], 1.3, (0, 0, 0), "HULL_LIGHT", along="y", top="HULL")
    return m


MODELS = [belt_straight, load_metal]
