"""What crews build to guard the landing pad."""

import math

import bmesh
from kit import Model, Point
from mathutils import Matrix


def tilt(m: Model, before: set[bmesh.types.BMVert], at: Point, turn: float, rise: float) -> None:
    """Lays down every part added since the model had only the corners `before`.

    It was drawn upright on the origin. Now it stands on `at` and points towards `turn`,
    where 0 is +X and 90 is the back, and `rise` degrees above the ground.
    """
    lean = Matrix.Rotation(math.radians(turn), 4, "Z") @ Matrix.Rotation(math.radians(90 - rise), 4, "Y")
    place = Matrix.Translation(at) @ lean
    bmesh.ops.transform(m.whole, matrix=place, verts=[corner for corner in m.whole.verts if corner not in before])
    m.whole.normal_update()


# The beacon.


def dish(m: Model, lit: bool) -> None:
    """The beacon's wide bowl, open to the sky, standing on the origin."""
    # Up the outside, over the rim and down the inside.
    rows = [(0, 0), (0.6, 0), (1.35, 0.42), (2.0, 0.92), (2.06, 1.0), (2.06, 1.2), (1.98, 1.28), (1.62, 1.28), (1.55, 1.2), (1.25, 0.82), (0.85, 0.5), (0, 0.4)]
    colours = ["HULL_DARK", "HULL_DARK", "HULL_DARK", "RUST", "RUST", "RUST", "HULL", "HULL", "ASH_DARK", "ASH_DARK", "ASH_DARK"]
    m.lathe(rows, (0, 0, 0), colours, sides=8)
    for step in range(8):
        # Ribs hold the bowl from outside, and a lighter rib runs down the inside to the lamp.
        a = step * math.pi / 4 + math.pi / 8
        c, d = math.cos(a), math.sin(a)
        m.tube([(1.62 * c, 1.62 * d, 1.2), (1.22 * c, 1.22 * d, 0.8), (0.75 * c, 0.75 * d, 0.5)], 0.07, "HULL_DARK", sides=4)
        m.box((0.3, 0.34, 0.42), (2.05 * c, 2.05 * d, 0.92), "HULL_DARK", turn=math.degrees(a), bevel=0.05)
    m.drum(0.78, 0.2, (0, 0, 0.4), "HULL", sides=12, bevel=0.05)
    m.lathe([(0.5, 0.55), (0.52, 0.9), (0.38, 1.18), (0, 1.3)], (0, 0, 0), "LAMP" if lit else "ASH_DARK", sides=12)


def leg(m: Model, turn: float, top: float) -> None:
    """One leg of the tripod. It goes on below the ground, so that it still stands on a slope."""
    out = (math.cos(math.radians(turn)), math.sin(math.radians(turn)))

    def spot(r: float, z: float) -> Point:
        return (out[0] * r, out[1] * r, z)

    high = 0.3 + 0.35 * (2.2 - top)
    m.tube([spot(high, top), spot(2.75, 0.1), spot(3.0, -1.5)], 0.31, "HULL", sides=4, caps=True, bevel=0.07)
    # A sleeve half way, a round foot with bolts, and a piston above the leg.
    share = top / 2.2
    m.tube([spot(1.75, 0.98 * share), spot(2.15, 0.62 * share)], 0.39, "HULL_DARK", sides=4, caps=True, bevel=0.06)
    foot = spot(2.7, 0)
    m.lathe([(0.7, -0.3), (0.72, 0.16), (0.5, 0.42), (0, 0.42)], foot, "RUST", sides=6)
    m.bolts(3, 0.36, 0.4, 0.09, at=foot[:2], colour="HULL_DARK", start=turn + 45)


def beacon() -> Model:
    """Calls falling slag to itself, once. Its signature is a wide bowl, open to the sky, on three spread legs."""
    m = Model("beacon", "defences", 2500)
    for turn in (90, 210, 330):
        leg(m, turn, 2.2)
    # The machinery under the bowl, and a cable from it to a box on the ground.
    m.drum(0.62, 0.9, (0, 0, 1.15), "HULL_DARK", sides=12, bevel=0.08)
    m.drum(0.72, 0.18, (0, 0, 1.5), "HULL", sides=12, bevel=0.05)
    m.box((0.95, 0.7, 0.75), (1.9, 0.75, 0), "HULL", turn=20, bevel=0.09)
    m.box((0.5, 0.08, 0.3), (1.99, 0.41, 0.28), "ASH_DARK", turn=20)
    m.tube([(1.55, 0.7, 0.5), (1.1, 0.5, 0.42), (0.7, 0.3, 0.75), (0.45, 0.2, 1.3)], 0.08, "ASH_DARK", sides=5)
    before = set(m.whole.verts)
    dish(m, lit=True)
    tilt(m, before, (0, 0, 1.9), 90, 90)
    return m


def beacon_broken() -> Model:
    """The slag came down on it: a torn piece of the bowl leans on the one leg that is left, and the lamp is out."""
    m = Model("beacon_broken", "defences", 2500)
    dish(m, False)
    m.break_off((0.45, 0, 0), (1, 0.35, 0.1))
    tilt(m, set(), (0.3, -0.2, 0.75), -50, 58)
    leg(m, 90, 1.7)
    leg(m, 210, 0.6)
    m.tube([(1.2, -1.5, 0.2), (3.0, -1.0, 0.25)], 0.3, "HULL", sides=4, caps=True)
    m.rubble([(2.0, 0.6, 1.0), (-1.4, -2.0, 0.7), (0.6, 2.0, 0.6)], "RUST")
    return m


MODELS = [beacon, beacon_broken]
