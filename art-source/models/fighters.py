"""The machines that the player builds to fight. Nobody sits in them.

The outpost builds them, so they share the cut corners, the green paint and the warm lamps of the ground gun. A later
kind can keep the base and change the top, or add parts to the flat deck at the back.
"""

import math

from mathutils import Matrix

from defences import tilt
from kit import Model

FOLDER = "vehicles"
TOP = 1.3  # How high the game lifts `fighter_top` on `fighter_base`.
TRACK = [(-1.75, 0), (1.75, 0), (2.4, 0.5), (2.3, 0.95), (-2.3, 0.95), (-2.5, 0.55)]


def track(m: Model, side: int, guarded: bool = True) -> None:
    """One wide crawler track and the painted plate over it."""
    x = side * 1.65
    m.slab(TRACK, 0.95, (x, 0, 0), "ASH_DARK", bevel=0.06)
    # Without its plate the whole upper run shows. Otherwise only the ends do.
    for y in (-2.1, 2.05) if guarded else (-2.1, -1.5, -0.9, -0.3, 0.3, 0.9, 1.5, 2.05):
        m.box((1.05, 0.22, 0.12), (x, y, 0.92), "HULL_DARK")
    for y in (-1.3, 0, 1.3):
        m.drum(0.3, 0.12, (side * 2.15, y, 0.45), "HULL", sides=6, axis="x")
    if guarded:
        m.slab([(-1.85, 0.95), (1.8, 0.95), (1.65, 1.2), (-1.6, 1.2)], 1.15, (x + side * 0.05, 0, 0), "PAINT", bevel=0.06)
        for y in (-0.9, 0.9):
            m.box((1.2, 0.24, 0.3), (x + side * 0.05, y, 0.97), "HULL_DARK", bevel=0.04)


def hull(m: Model, lamps: tuple[int, ...] = (-1, 1)) -> None:
    """The body between the tracks, with its lit `lamps`. It is dark, so that the tracks and the top stand apart from far away."""
    m.slab([(-2.0, 0.4), (1.9, 0.4), (2.1, 0.8), (1.9, 1.1), (-1.1, 1.1), (-2.2, 0.7)], 2.4, (0, 0, 0), "HULL_DARK", bevel=0.09)
    m.slab([(-2.5, 0.3), (-2.25, 0.3), (-1.95, 0.85), (-2.2, 0.85)], 2.1, (0, 0, 0), "HULL_DARK", bevel=0.05)
    for side in (-1, 1):
        m.box((0.5, 0.16, 0.2), (side * 0.7, -1.88, 0.82), "LAMP" if side in lamps else "ASH_DARK")
    m.drum(1.1, 0.25, (0, -0.1, TOP - 0.25), "HULL_DARK", sides=10)
    for x in (-0.6, 0, 0.6):
        m.box((0.34, 0.6, 0.1), (x, 1.5, 1.08), "HULL")


def turret(m: Model, lit: bool = True, long: float = 1.8, plates: tuple[int, ...] = (-1, 1), thick: float = 0.3) -> None:
    """A flat, wide top with one short, thick barrel, and a lit slot where the ground gun has an open back.

    It carries no soot, so that it is paler than the body and shows from far away where it aims.
    """
    m.sooty = False
    m.drum(0.95, 0.15, (0, 0, 0), "HULL_DARK", sides=10)
    outline = [(-0.55, -1.15), (0.55, -1.15), (1.15, -0.35), (1.15, 0.6), (0.7, 1.15), (-0.7, 1.15), (-1.15, 0.6), (-1.15, -0.35)]
    m.slab(outline, 0.6, (0, 0, 0.12), "HULL", along="z", bevel=0.12)
    for side in plates:
        m.slab([(side * x, y) for x, y in ((0.45, -1.3), (0.7, -1.3), (1.4, -0.4), (1.4, 0.65), (1.12, 0.65), (1.12, -0.3))], 0.62, (0, 0, 0.16),
               "PAINT", along="z", bevel=0.05)
    m.box((0.85, 1.0, 0.25), (0, 0.45, 0.7), "HULL_DARK", bevel=0.06)
    m.box((0.95, 0.14, 0.16), (0, -0.55, 0.72), "LAMP" if lit else "ASH_DARK")
    m.drum(thick, long, (0, -1.0 - long / 2, 0.45), "HULL", sides=8, axis="y")
    if long > 1:
        m.drum(thick + 0.12, 0.55, (0, -0.95 - long, 0.45), "HULL", sides=8, axis="y")


def fighter_base() -> Model:
    """Two wide tracks with a low body between them. Its signature from above is a broad H, where a crew is three dots."""
    m = Model("fighter_base", FOLDER, 1500)
    hull(m)
    for side in (-1, 1):
        track(m, side)
    return m


def torn_plate(m: Model) -> None:
    """Half of the plate over the left track. It hangs out over the side and breaks the outline."""
    m.slab([(-1.5, 1.1), (-1.55, 1.3), (-2.9, 0.85), (-3.3, 0.25), (-3.1, 0.2), (-2.75, 0.7)], 1.5, (0, 1.2, 0), "PAINT", along="y", turn=8, bevel=0.04)


def fighter_base_damaged() -> Model:
    """Still drives, but one plate is torn in two: half is gone, and half hangs out over the side and breaks the outline. One lamp is out."""
    m = Model("fighter_base_damaged", FOLDER, 1500)
    hull(m, (1,))
    track(m, 1)
    track(m, -1, False)
    torn_plate(m)
    return m


def fighter_top() -> Model:
    """The part that turns. It stands on the origin, and the game lifts it to TOP."""
    m = Model("fighter_top", FOLDER, 1000)
    turret(m)
    return m


def sag(m: Model, nose: float) -> None:
    """Tips a damaged top to one side, with its barrel `nose` degrees down, and adds a bent pipe."""
    m.whole.transform(Matrix.Translation((0.1, 0, 0)) @ Matrix.Rotation(math.radians(-13), 4, "Y") @ Matrix.Rotation(math.radians(nose), 4, "X"))
    m.whole.normal_update()
    m.tube([(0.5, 0.9, 0.7), (0.75, 1.2, 1.25), (0.6, 1.5, 1.5)], 0.08, "HULL_DARK", sides=4, caps=True)


def fighter_top_damaged() -> Model:
    """Goes on `fighter_base_damaged`. It sags to one side, without the plate there, and its slot is dark."""
    m = Model("fighter_top_damaged", FOLDER, 1000)
    turret(m, False, plates=(1,))
    sag(m, 7)
    return m


def fighter_broken() -> Model:
    """A wreck for a crew to gather: the top lies beside the body, and a track has run off its wheels."""
    m = Model("fighter_broken", FOLDER, 2500)
    turret(m, False, 0.9)
    m.sooty = True
    tilt(m, set(), (1.6, -1.5, 0.75), -35, 35)
    before = set(m.whole.verts)
    hull(m, ())
    track(m, -1)
    m.break_off((0, 1.0, 0.8), (0.35, 1, 0.3))
    for corner in m.whole.verts:
        if corner not in before:
            corner.co.z += -0.15 + corner.co.x * 0.1
    m.slab([(-2.6, 0), (2.2, 0), (2.3, 0.16), (-2.6, 0.16)], 0.95, (2.6, 1.3, 0), "ASH_DARK", turn=24)
    m.rubble([(-0.9, 2.3, 0.9), (0.9, 1.9, 0.7)], "HULL")
    m.rubble([(-2.0, 2.0, 0.8)], "PAINT")
    return m


# What upgrades change. Each part changes the outline, so that it shows from far away in any color. None reaches higher than the barrel.


def side_plate(m: Model, side: int, y: float, long: float, out: float = 0) -> None:
    """A thick plate that hangs beside a track, away from it, on two arms. `out` bends its lower edge further out."""
    low, high = side * (2.75 + out), side * 2.55
    m.slab([(low, 0.2 + out / 3), (low + side * 0.2, 0.25 + out / 3), (high + side * 0.2, 1.3), (high, 1.3)], long, (0, y, 0), "HULL", along="y", bevel=0.05)
    for along in (-long / 4, long / 4):
        m.box((0.6, 0.16, 0.16), (side * 2.35, y + along, 0.98), "HULL_DARK")


def fighter_base_plated() -> Model:
    """Extra plates: three stand off each side, with gaps between them, so that the straight sides look like teeth."""
    m = Model("fighter_base_plated", FOLDER, 1800)
    hull(m)
    for side in (-1, 1):
        track(m, side)
        for y in (-1.6, 0, 1.6):
            side_plate(m, side, y, 1.15)
    return m


def fighter_base_plated_damaged() -> Model:
    """As the plain one, damaged, and of the left plates only a bent one is left."""
    m = Model("fighter_base_plated_damaged", FOLDER, 1800)
    hull(m, (1,))
    track(m, 1)
    for y in (-1.6, 0, 1.6):
        side_plate(m, 1, y, 1.15)
    track(m, -1, False)
    torn_plate(m)
    side_plate(m, -1, -1.6, 1.15, 0.5)
    return m


def plow(m: Model, side: int) -> None:
    """Half of the front plate. Both halves meet in a point, so that from above the rig looks like an arrow."""
    outline = [(0, -3.5), (side * 3.0, -2.35), (side * 3.0, -1.95), (0, -3.05)]
    m.slab(outline, 1.1, (0, 0, 0.18), "HULL", along="z", bevel=0.08)
    m.slab([(side * 0.5, -3.42), (side * 2.5, -2.66), (side * 2.5, -2.5), (side * 0.5, -3.2)], 0.62, (0, 0, 0.42), "PAINT", along="z", bevel=0.04)
    m.box((0.3, 0.9, 0.3), (side * 0.9, -2.4, 0.5), "HULL_DARK")


def long_plate(m: Model, side: int) -> None:
    """One heavy plate along the whole side."""
    m.slab([(side * 2.85, 0.2), (side * 3.1, 0.25), (side * 2.85, 1.3), (side * 2.3, 1.3), (side * 2.3, 1.1), (side * 2.6, 1.1)], 4.4, (0, 0.2, 0), "HULL",
           along="y", bevel=0.07)
    for y in (-1.3, 0.2, 1.7):
        m.slab([(side * 2.9, 0.3), (side * 3.25, 0.35), (side * 3.0, 1.2), (side * 2.8, 1.2)], 0.3, (0, y, 0), "HULL_DARK", along="y")


def fighter_base_armored() -> Model:
    """Double armor: wider, with one closed plate on each side and a pointed plate across the whole front."""
    m = Model("fighter_base_armored", FOLDER, 1800)
    hull(m)
    for side in (-1, 1):
        track(m, side)
        long_plate(m, side)
        plow(m, side)
    return m


def fighter_base_armored_damaged() -> Model:
    """The left side and the left half of the front are gone, so only half an arrow is left."""
    m = Model("fighter_base_armored_damaged", FOLDER, 1800)
    hull(m, (1,))
    track(m, 1)
    long_plate(m, 1)
    plow(m, 1)
    track(m, -1, False)
    torn_plate(m)
    m.box((0.3, 0.9, 0.3), (-0.9, -2.4, 0.5), "HULL_DARK")
    return m


def long_gun(m: Model) -> None:
    """A weight at the back against the long barrel, and the rest that holds it."""
    m.box((1.3, 0.7, 0.6), (0, 1.5, 0.2), "HULL", bevel=0.07)
    m.box((0.62, 1.1, 0.5), (0, -1.6, 0.2), "HULL", bevel=0.06)


def fighter_top_long() -> Model:
    """Its barrel is thin and twice as long, and reaches far over the front of the base."""
    m = Model("fighter_top_long", FOLDER, 1000)
    turret(m, long=3.9, thick=0.2)
    long_gun(m)
    return m


def fighter_top_long_damaged() -> Model:
    """Sags like the plain one. The barrel hangs less, because a long one would reach the ground."""
    m = Model("fighter_top_long_damaged", FOLDER, 1000)
    turret(m, False, 3.9, (1,), 0.2)
    long_gun(m)
    sag(m, 4)
    return m


MODELS = [
    fighter_base, fighter_base_damaged, fighter_top, fighter_top_damaged, fighter_broken,
    fighter_base_plated, fighter_base_plated_damaged, fighter_base_armored, fighter_base_armored_damaged, fighter_top_long, fighter_top_long_damaged,
]
