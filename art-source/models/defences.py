"""What crews put up to guard the landing pad."""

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


def dish(m: Model, lit: bool) -> None:
    """The beacon's wide bowl, open to the sky, standing on the origin."""
    # Up the outside, over the rim and down the inside.
    rows = [(0, 0), (0.6, 0), (2.0, 0.95), (2.0, 1.25), (1.45, 1.25), (0.95, 0.6), (0, 0.4)]
    m.lathe(rows, (0, 0, 0), ["HULL_DARK", "HULL_DARK", "RUST", "HULL", "ASH_DARK", "ASH_DARK"])
    m.drum(0.55, 0.85, (0, 0, 0.42), "LAMP" if lit else "ASH_DARK", upper=0.35, sides=6)


def leg(m: Model, turn: float, top: float) -> None:
    """One leg of the tripod. It goes on below the ground, so that it still stands on a slope."""
    out = (math.cos(math.radians(turn)), math.sin(math.radians(turn)))
    path = [(out[0] * r, out[1] * r, z) for r, z in ((0.3 + 0.35 * (2.2 - top), top), (2.75, 0.1), (3.0, -1.5))]
    m.tube(path, 0.3, "HULL", sides=4, caps=True)
    m.drum(0.6, 0.5, (out[0] * 2.7, out[1] * 2.7, -0.2), "RUST", sides=6)


def beacon() -> Model:
    """Calls falling slag to itself, once. Its signature is a wide bowl, open to the sky, on three spread legs."""
    m = Model("beacon", "defences", 500)
    for turn in (90, 210, 330):
        leg(m, turn, 2.2)
    before = set(m.whole.verts)
    dish(m, lit=True)
    tilt(m, before, (0, 0, 1.9), 90, 90)
    return m


def beacon_broken() -> Model:
    """The slag came down on it: a torn piece of the bowl leans on the legs that are left, and the lamp is out."""
    m = Model("beacon_broken", "defences", 500)
    dish(m, False)
    m.break_off((0.45, 0, 0), (1, 0.35, 0.1))
    tilt(m, set(), (0.3, -0.2, 0.75), -50, 58)
    leg(m, 90, 1.7)
    leg(m, 210, 0.6)
    m.tube([(1.2, -1.5, 0.2), (3.0, -1.0, 0.25)], 0.3, "HULL", sides=4, caps=True)
    m.rubble([(2.0, 0.6, 1.0), (-1.4, -2.0, 0.7), (0.6, 2.0, 0.6)], "RUST")
    return m


MODELS = [beacon, beacon_broken]
