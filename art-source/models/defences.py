"""What crews build and load to guard the landing pad: a beacon, a gun, walls of cold slag, and the charge for the gun."""

import math
from itertools import pairwise

import bmesh
from kit import FOOTING, Model, Point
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
    """The slag came down on it: a torn piece of the bowl leans on the one leg that is left, and the lamp is out."""
    m = Model("beacon_broken", "defences", 500)
    dish(m, False)
    m.break_off((0.45, 0, 0), (1, 0.35, 0.1))
    tilt(m, set(), (0.3, -0.2, 0.75), -50, 58)
    leg(m, 90, 1.7)
    leg(m, 210, 0.6)
    m.tube([(1.2, -1.5, 0.2), (3.0, -1.0, 0.25)], 0.3, "HULL", sides=4, caps=True)
    m.rubble([(2.0, 0.6, 1.0), (-1.4, -2.0, 0.7), (0.6, 2.0, 0.6)], "RUST")
    return m


# The gun. When it points at the sky, its muzzle leans to the back. The crew loads it from the front, and the camera,
# which looks from the front, sees the full length of the barrel. Leaning forwards, it would point into the camera.

PIVOT = (0, -1.2, 2.6)


BREECH = ([(0, -2.1), (0.8, -2.1), (1.15, -1.7), (1.15, 0.7), (0.85, 1.1)], ["HULL_DARK", "HULL", "HULL", "HULL"])
MUZZLE = ([(0.85, 1.1), (0.8, 4.05), (1.12, 4.05), (1.12, 4.95), (0.74, 4.95), (0.65, 4.3), (0, 4.3)],
          ["HULL", "RUST", "RUST", "HULL_LIGHT", "ASH_DARK", "ASH_DARK"])


def barrel(m: Model, at: Point, turn: float, rise: float, parts: tuple = (BREECH, MUZZLE)) -> None:
    """The barrel, turning on `at`. With only one of its `parts`, the torn end is closed and dark."""
    before = set(m.whole.verts)
    for rows, colours in parts:
        m.lathe(rows, (0, 0, 0), colours, sides=10)
    if len(parts) == 1:
        m.lathe([(0.85, 1.1), (0, 1.3)] if BREECH in parts else [(0, 0.9), (0.85, 1.1)], (0, 0, 0), "ASH_DARK", sides=10)
    tilt(m, before, at, turn, rise)


def mount(m: Model, lit: bool) -> None:
    """The round turntable, the two cheeks that carry the barrel, and the crew's sight box."""
    m.round_base(3.8, sides=16)
    m.lathe([(3.45, 0.3), (3.45, 0.75), (3.05, 0.75), (3.05, 0.45), (0, 0.45)], (0, 0, 0),
            ["HULL", "HULL", "ASH_DARK", "ASH_DARK"], sides=16)
    _, y, z = PIVOT
    for side in (-1, 1):
        m.slab([(y - 1.3, 0.45), (y + 2.2, 0.45), (y + 0.6, z + 0.6), (y - 0.6, z + 0.6)], 0.5, (side * 1.5, 0, 0), "HULL_DARK")
        m.drum(0.5, 0.3, (side * 1.85, y, z), "RUST", sides=8, axis="x")
    m.box((1.0, 1.6, 1.3), (-2.35, -0.6, 0.45), "HULL", top="HULL_DARK")
    m.box((0.75, 0.12, 0.4), (-2.35, -1.45, 1.1), "LAMP" if lit else "ASH_DARK")


def gun(rise: float = 63, turned: bool = False) -> Model:
    """Breaks slag in the air. Its signature is one long, fat barrel on a round turntable.

    `rise` is how far the barrel points up. `turned` swings the whole gun round, so that its muzzle points to the front.
    """
    m = Model("gun", "defences", 1200)
    mount(m, True)
    barrel(m, PIVOT, 90, rise)
    if turned:
        tilt(m, set(), (0, 0, 0), 180, 90)
    return m


def gun_level() -> Model:
    """The same gun, aimed at machines on the ground in front of it."""
    m = gun(rise=4, turned=True)
    m.name = "gun_level"
    return m


def gun_broken() -> Model:
    """The barrel has snapped in two: the breech leans on the turntable, and the muzzle lies across its torn edge."""
    m = Model("gun_broken", "defences", 1200)
    mount(m, False)
    m.break_off((0, 0, 1.4), (0.4, 0.15, 1))
    barrel(m, (-0.5, 1.1, 1.9), 125, 35, (BREECH,))
    barrel(m, (-1.6, -1.6, 1.5), -8, -5, (MUZZLE,))
    m.rubble([(1.9, 1.6, 1.5), (-2.4, -2.0, 1.0)], "HULL_DARK", z=0.45)
    return m


# Walls of cold slag. Eight pieces close a ring round the landing pad, which is 20 m across. The front is the outer side.

INNER = 8.3  # Length of the side that faces the pad. The outer side is longer, because the ends are cut for the corners.
THICK = 2.5
AWAY = INNER / 2 / math.tan(math.pi / 8) + THICK / 2  # From the middle of the pad to the middle of a piece.
FRAMES = (-2.9, 0, 2.9)


def course(m: Model, cuts: list[float], low: float, high: float, thick: float, seed: int, *,
           worn: dict[int, float] | None = None, top: float = 0.88) -> None:
    """One row of rough blocks from end to end.

    `cuts` says where one block ends and the next starts, from -1 to 1. `worn` gives single
    blocks another height, or 0 for a block that is gone. `top` scales the upper side of each.
    """
    for number, (left, right) in enumerate(pairwise(cuts)):
        height = (worn or {}).get(number, high)
        if not height:
            continue
        part = bmesh.new()
        rings = []
        for z, size in ((low, 1), (height, top)):
            ring = []
            for corner, (end, side) in enumerate(((left, -1), (right, -1), (right, 1), (left, 1))):
                y = side * thick / 2
                # Every cut fans out from the middle of the pad, so that the two ends meet the next pieces.
                x = end * INNER / 2 * (AWAY - y) / (AWAY - THICK / 2)
                middle = (left + right) / 2 * INNER / 2 * (AWAY / (AWAY - THICK / 2))
                lump = 0.17 * math.sin(seed * 5.1 + number * 2.7 + corner * 1.9) if size < 1 else 0
                ring.append(part.verts.new((middle + (x - middle) * size, y * (size + lump), z + lump * 1.6)))
            rings.append(ring)
        part.faces.new(rings[1])
        for a in range(4):
            b = (a + 1) % 4
            part.faces.new([rings[0][a], rings[0][b], rings[1][b], rings[1][a]])
        m.add(part, "HULL_DARK" if (number + seed) % 3 == 0 else "ASH_DARK", Matrix.Identity(4))


def frame(m: Model, x: float, height: float = 3.0) -> None:
    """A steel hoop over the wall that holds the blocks together."""
    m.slab([(-1.5, -0.4), (1.5, -0.4), (1.45, 1.5), (1.05, height), (-1.05, height), (-1.45, 1.5)], 0.42, (x, 0, 0), "HULL")


def slag_wall_low() -> Model:
    """Half raised: one row of blocks between bare posts. Its signature is six posts that stand up like teeth."""
    m = Model("slag_wall_low", "defences", 200)
    course(m, [-1, -0.52, 0.06, 0.5, 1], -FOOTING, 0.85, THICK, 1)
    for x in FRAMES:
        for side in (-1, 1):
            m.box((0.45, 0.45, 2.5), (x, side * 1.35, -0.4), "HULL", shift=(0, -side * 0.1))
    return m


def slag_wall(low: dict[int, float] | None = None, high: dict[int, float] | None = None,
              frames: tuple[float, ...] = FRAMES) -> Model:
    """Keeps out machines. Its signature is a long, dark bank of rough blocks under three pale steel hoops."""
    m = Model("slag_wall", "defences", 200)
    course(m, [-1, -0.52, 0.06, 0.5, 1], -FOOTING, 1.3, THICK, 1, worn=low)
    course(m, [-1, -0.7, -0.24, 0.26, 0.72, 1], 1.0, 2.6, 2.1, 2, worn=high)
    for x in frames:
        frame(m, x)
    return m


def slag_wall_cracked() -> Model:
    """Hit once: the middle is knocked out, so that the outline has a deep notch, and the blocks lie in front."""
    m = slag_wall(low={1: 0.8, 2: 0.45}, high={2: 0, 3: 0, 1: 1.9}, frames=(FRAMES[0],))
    m.name = "slag_wall_cracked"
    m.tube([(2.9, 1.3, 0.2), (2.9, 1.1, 2.2), (2.4, -0.6, 2.1)], 0.24, "HULL", sides=4, caps=True)
    m.rubble([(0.5, -1.8, 1.6), (2.2, -1.9, 1.2)], "ASH_DARK", z=-0.1)
    return m


def slag_wall_broken() -> Model:
    """Crumbled: a low, ragged heap that crews can walk over, with bent hoops sticking out."""
    m = Model("slag_wall_broken", "defences", 200)
    course(m, [-1, -0.45, 0.1, 0.6, 1], -FOOTING, 0.4, 2.9, 4, top=0.8)
    m.rubble([(-3.2, -1.4, 1.3), (-1.5, 1.3, 1.1), (0.3, -1.6, 1.4), (1.6, 0.9, 1.2), (3.3, -1.2, 1.0)], "ASH_DARK", z=-0.05)
    m.tube([(-2.6, 0.7, 0.3), (-0.9, -0.8, 0.75)], 0.22, "HULL", sides=4, caps=True)
    m.tube([(2.2, -0.6, 0.6), (4.0, 0.6, 0.6)], 0.22, "HULL", sides=4, caps=True)
    return m


def charge() -> Model:
    """A powder charge for the gun, carried by one crew. Its signature is a single upright shell with a pointed nose."""
    m = Model("charge", "goods", 60)
    m.lathe([(0.19, 0), (0.19, 0.36), (0.16, 0.45), (0, 0.72)], (0, 0, 0), ["HULL", "HULL_DARK", "RUST"], sides=8)
    return m


MODELS = [beacon, beacon_broken, gun, gun_level, gun_broken,
          slag_wall_low, slag_wall, slag_wall_cracked, slag_wall_broken, charge]
