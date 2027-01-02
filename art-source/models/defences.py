"""What crews build to guard the landing pad: a beacon and walls of cold slag, and the powder charge that they carry."""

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
    rows = [(0, 0), (0.6, 0), (1.35, 0.42), (2.0, 0.92), (2.06, 1.0), (2.06, 1.2), (1.98, 1.28), (1.62, 1.28), (1.55, 1.2), (1.25, 0.82), (0.85, 0.5), (0, 0.4)]
    colours = ["HULL_DARK", "HULL_DARK", "HULL_DARK", "PAINT", "PAINT", "PAINT", "HULL", "HULL", "ASH_DARK", "ASH_DARK", "ASH_DARK"]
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
    m.lathe([(0.7, -0.3), (0.72, 0.16), (0.5, 0.42), (0, 0.42)], foot, "PAINT", sides=6)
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
    m.rubble([(2.0, 0.6, 1.0), (-1.4, -2.0, 0.7), (0.6, 2.0, 0.6)], "PAINT")
    return m


# The ground gun. A crew sets it up and can pack it up again. Its top is a model of its own, so that the game can turn it.

TOP = 1.25  # How high the top turns.


def gun_feet(m: Model, turns: tuple[int, ...] = (45, 135, 225, 315)) -> None:
    """Four flat feet in a cross, or those that are left, and the ring that the top turns on."""
    for turn in turns:
        c, d = math.cos(math.radians(turn)), math.sin(math.radians(turn))
        m.tube([(0.4 * c, 0.4 * d, 0.8), (1.7 * c, 1.7 * d, 0.42), (2.5 * c, 2.5 * d, 0.2)], 0.24, "HULL", sides=4, caps=True, bevel=0.05)
        m.box((1.15, 1.15, 0.3 + 1), (2.5 * c, 2.5 * d, -1), "HULL_DARK", narrow=(0.8, 0.8), turn=turn, bevel=0.07)
        m.drum(0.16, 0.25, (2.5 * c, 2.5 * d, 0.28), "PAINT", sides=6)
    m.drum(0.95, 0.75, (0, 0, 0.3), "HULL_DARK", sides=10, upper=0.8, bevel=0.06)
    m.drum(1.05, 0.2, (0, 0, TOP - 0.2), "HULL", sides=10, bevel=0.05)


def barrels(m: Model, long: float = 3.6) -> None:
    """Two level barrels side by side, pointing to the front, with a thick muzzle on each."""
    for x in (-0.36, 0.36):
        m.drum(0.2, long, (x, -0.6 - long / 2, 0.75), "HULL_DARK", sides=8, axis="y")
        m.drum(0.32, 0.6, (x, -0.6 - long, 0.75), "HULL", sides=8, axis="y")
    m.box((1.25, 0.35, 0.6), (0, -1.9, 0.45), "HULL", bevel=0.06)


def shield_plate(m: Model) -> None:
    """The wide armour that the crew stands behind. It leans back and has a gap for the barrels."""
    for side in (-1, 1):
        m.slab([(-1.15, -0.05), (-0.85, -0.05), (-0.25, 1.75), (-0.5, 1.75)], 1.0, (side * 1.2, 0, 0), "PAINT", bevel=0.06)
        m.slab([(-1.22, 0.2), (-1.0, 0.2), (-0.42, 1.82), (-0.62, 1.82)], 0.2, (side * 1.68, 0, 0), "HULL", bevel=0)
    m.slab([(-0.72, 1.15), (-0.45, 1.15), (-0.25, 1.75), (-0.5, 1.75)], 1.5, (0, 0, 0), "HULL", bevel=0.05)


def gun_body(m: Model) -> None:
    """What every top turns on and with."""
    m.drum(0.9, 0.25, (0, 0, 0), "HULL_DARK", sides=10, bevel=0.05)
    m.box((1.5, 1.9, 0.95), (0, 0.05, 0.2), "HULL", narrow=(0.85, 0.9), bevel=0.1)


def gun_fittings(m: Model) -> None:
    """The drum of powder, the lit sight and the two handles."""
    m.drum(0.5, 0.75, (1.12, 0.45, 0.6), "HULL_DARK", sides=8, axis="x", bevel=0.05)
    m.box((0.5, 0.5, 0.35), (-0.35, 0.3, 1.15), "HULL", bevel=0.05)
    m.box((0.36, 0.08, 0.2), (-0.35, 0.03, 1.22), "LAMP")
    for x in (-0.45, 0.45):
        m.tube([(x, 0.95, 0.7), (x, 1.5, 0.95)], 0.09, "HULL_DARK", sides=4, caps=True)


def ground_gun_top() -> Model:
    """The part that turns: it stands on the origin, and the game lifts it to the top of `ground_gun_base`."""
    m = Model("ground_gun_top", "defences", 1000)
    gun_body(m)
    barrels(m)
    shield_plate(m)
    gun_fittings(m)
    return m


def ground_gun_top_heavy() -> Model:
    """Upgraded for damage: one barrel, short and as thick as a person, where the plain top has two."""
    m = Model("ground_gun_top_heavy", "defences", 1000)
    gun_body(m)
    m.drum(0.5, 1.9, (0, -1.7, 0.75), "HULL_DARK", sides=10, axis="y", bevel=0.05)
    m.drum(0.72, 0.85, (0, -2.75, 0.75), "HULL", sides=10, axis="y", bevel=0.07)
    m.drum(0.42, 0.06, (0, -3.19, 0.75), "ASH_DARK", sides=10, axis="y")
    m.box((1.5, 0.5, 1.15), (0, -1.5, 0.15), "HULL", bevel=0.08)
    shield_plate(m)
    gun_fittings(m)
    return m


def ground_gun_top_long() -> Model:
    """Upgraded for reach: one thin barrel, half as long again, held up by a mast with two stays, and a weight behind it."""
    m = Model("ground_gun_top_long", "defences", 1000)
    gun_body(m)
    m.drum(0.2, 5.9, (0, -3.55, 0.75), "HULL_DARK", sides=8, axis="y")
    m.drum(0.32, 0.7, (0, -6.3, 0.75), "HULL", sides=8, axis="y")
    m.box((0.7, 1.6, 0.6), (0, -1.9, 0.45), "HULL", bevel=0.06)
    m.slab([(-0.75, 1.1), (-0.35, 1.1), (-0.2, 2.5), (-0.45, 2.5)], 0.3, (0, 0, 0), "HULL_DARK")
    for end in ((0, -4.6, 0.95), (0, 1.5, 1.0)):
        m.tube([(0, -0.33, 2.42), end], 0.07, "HULL", sides=4)
    m.box((1.3, 0.8, 0.8), (0, 1.55, 0.3), "HULL", bevel=0.08)
    shield_plate(m)
    gun_fittings(m)
    return m


def ground_gun_base() -> Model:
    """The part that stands still."""
    m = Model("ground_gun_base", "defences", 1000)
    gun_feet(m)
    return m


def ground_gun_base_armored() -> Model:
    """Plates that lean in close the gaps between the feet, so that from above the cross becomes a closed ring. The barrels pass over them."""
    m = Model("ground_gun_base_armored", "defences", 1000)
    gun_feet(m)
    for turn in (0, 90, 180, 270):
        a = math.radians(turn - 90)
        m.slab([(-0.3, -1), (0.1, -1), (0.1, 0), (0.5, 1.05), (0.2, 1.05), (-0.3, 0.1)], 2.7, (2.45 * math.cos(a), 2.45 * math.sin(a), 0), "HULL", turn=turn, bevel=0.06)
        m.slab([(-0.38, 0.2), (-0.1, 0.2), (0.25, 0.92), (0.05, 0.92)], 1.5, (2.45 * math.cos(a), 2.45 * math.sin(a), 0), "PAINT", turn=turn, bevel=0.04)
    return m


def ground_gun_packed() -> Model:
    """Folded up for the way: feet and barrels lie on a low sledge that a crew pulls. Its signature is long and flat."""
    m = Model("ground_gun_packed", "defences", 1000)
    for side in (-1, 1):
        m.slab([(-2.5, 0.35), (-2.1, 0.02), (2.0, 0.02), (2.0, 0.24), (-2.0, 0.24), (-2.4, 0.5)], 0.24, (side * 0.75, 0, 0), "HULL", bevel=0.04)
        m.box((0.75, 1.2, 0.2), (side * 0.5, 1.0, 0.95), "PAINT", bevel=0.05)
        m.drum(0.2, 3.0, (side * 0.36, -0.9, 0.62), "HULL_DARK", sides=8, axis="y")
        m.drum(0.32, 0.5, (side * 0.36, -2.4, 0.62), "HULL", sides=8, axis="y")
        m.tube([(side * 0.95, -1.4, 0.5), (side * 0.95, 1.6, 0.5)], 0.18, "HULL", sides=4, caps=True)
    m.box((1.9, 3.4, 0.16), (0, 0, 0.22), "HULL_DARK", bevel=0.04)
    m.box((1.4, 1.4, 0.65), (0, 1.0, 0.36), "HULL", bevel=0.08)
    m.box((1.7, 0.2, 0.62), (0, -0.7, 0.36), "ASH_DARK")
    m.tube([(-0.75, -2.4, 0.35), (0, -3.5, 0.75), (0.75, -2.4, 0.35)], 0.07, "ASH_DARK", sides=4)
    return m


def ground_gun_broken() -> Model:
    """Knocked over: the top lies on its side beside the feet, with one barrel gone."""
    m = Model("ground_gun_broken", "defences", 1000)
    m.box((1.5, 1.9, 0.95), (0, 0.05, 0.2), "HULL", narrow=(0.85, 0.9), bevel=0.1)
    shield_plate(m)
    barrels(m, 1.6)
    m.break_off((0, -2.0, 0), (0.3, -1, 0.2))
    tilt(m, set(), (1.5, -1.3, 0.7), -60, 28)
    gun_feet(m, (135, 225))
    m.tube([(-0.6, -3.0, 0.25), (-3.0, -1.9, 0.3)], 0.2, "HULL_DARK", sides=6, caps=True)
    m.tube([(1.0, 2.3, 0.2), (2.7, 1.4, 0.25)], 0.24, "HULL", sides=4, caps=True)
    m.rubble([(1.9, -1.9, 0.8), (-1.2, 1.9, 0.7)], "HULL", z=0)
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
    """Up to 20 health, too low to trap a blast. Its signature is a flat, dark row of blocks with nothing pale on it."""
    m = Model("slag_wall_low", "defences", 400)
    course(m, [-1, -0.52, 0.06, 0.5, 1], -FOOTING, 0.85, THICK, 1)
    for x in FRAMES:
        for side in (-1, 1):
            m.box((0.45, 0.45, 1.5), (x, side * 1.35, -0.4), "HULL_DARK", shift=(0, -side * 0.1))
    return m


def slag_wall(low: dict[int, float] | None = None, high: dict[int, float] | None = None,
              frames: tuple[float, ...] = FRAMES) -> Model:
    """Above 20 health, when two that face each other trap a blast.

    Its signature is a tall, dark bank of rough blocks under pale steel hoops, with a painted ridge.
    """
    m = Model("slag_wall", "defences", 400)
    course(m, [-1, -0.52, 0.06, 0.5, 1], -FOOTING, 1.3, THICK, 1, worn=low)
    course(m, [-1, -0.7, -0.24, 0.26, 0.72, 1], 1.0, 2.6, 2.1, 2, worn=high)
    for x in frames:
        frame(m, x)
    if frames == FRAMES:
        m.box((7.2, 1.0, 0.5), (0, 0, 2.75), "PAINT", bevel=0)
    else:
        for x in frames:
            m.box((2.2, 1.0, 0.5), (x, 0, 2.75), "PAINT")
    return m


def slag_wall_cracked() -> Model:
    """Worn, but still above 20 health: a deep notch in the middle, and its blocks lie in front.

    Both ends keep their hoop and ridge, so that it is never taken for a low wall.
    """
    m = slag_wall(low={1: 0.5, 2: 0.4}, high={1: 0, 2: 0, 3: 0}, frames=(FRAMES[0], FRAMES[2]))
    m.name = "slag_wall_cracked"
    m.rubble([(0.5, -1.8, 1.6), (2.2, -1.9, 1.2)], "ASH_DARK", z=-0.1)
    return m


def slag_wall_broken() -> Model:
    """Crumbled: a low, ragged heap that crews can walk over, with bent hoops sticking out."""
    m = Model("slag_wall_broken", "defences", 400)
    course(m, [-1, -0.45, 0.1, 0.6, 1], -FOOTING, 0.4, 2.9, 4, top=0.8)
    m.rubble([(-3.2, -1.4, 1.3), (-1.5, 1.3, 1.1), (0.3, -1.6, 1.4), (1.6, 0.9, 1.2), (3.3, -1.2, 1.0)], "ASH_DARK", z=-0.05)
    m.tube([(-2.6, 0.7, 0.3), (-0.9, -0.8, 0.75)], 0.22, "HULL", sides=4, caps=True)
    m.tube([(2.2, -0.6, 0.6), (4.0, 0.6, 0.6)], 0.22, "HULL", sides=4, caps=True)
    return m


def charge() -> Model:
    """A powder charge, carried by one crew. Its signature is a single upright shell with a pointed nose."""
    m = Model("charge", "goods", 60, sharp=True)
    m.lathe([(0.19, 0), (0.19, 0.36), (0.16, 0.45), (0, 0.72)], (0, 0, 0), ["HULL", "HULL_DARK", "PAINT"], sides=8)
    return m


# The mortar, the mine and the watch mast.


def mortar_tube(m: Model) -> None:
    """A short tube as thick as a person is tall, with a wide black mouth. Drawn upright on the origin."""
    m.lathe([(0.5, -0.25), (0.8, 0.0), (0.8, 0.9), (0.68, 1.0), (0.68, 2.2), (0.9, 2.3), (0.9, 2.85), (0.62, 2.85), (0.55, 1.9), (0, 1.9)], (0, 0, 0),
            ["HULL_DARK", "HULL", "HULL", "HULL", "PAINT", "PAINT", "HULL", "ASH_DARK", "ASH_DARK"], sides=10)


def mortar_base() -> Model:
    """The part that stands still: one big, square plate, where the ground gun has four feet."""
    m = Model("mortar_base", "defences", 1000)
    m.base(5.6, 5.6, height=0.35, cut=1.0)
    for turn in (45, 135, 225, 315):
        c, d = math.cos(math.radians(turn)), math.sin(math.radians(turn))
        m.slab([(-0.35, 0.35), (0.35, 0.35), (0.2, 0.75), (-0.2, 0.75)], 1.3, (2.45 * c, 2.45 * d, 0), "PAINT", turn=turn + 90, bevel=0.06)
    m.drum(1.7, 0.35, (0, 0, 0.35), "HULL", sides=12, bevel=0.07)
    return m


def mortar_top() -> Model:
    """The part that turns, drawn on the origin. The game lifts it 0.7 m to the top of `mortar_base`. The tube leans to the front."""
    m = Model("mortar_top", "defences", 1000)
    mortar_tube(m)
    tilt(m, set(), (0, 0.35, 0.75), -90, 58)
    m.drum(1.45, 0.2, (0, 0, 0), "HULL_DARK", sides=12)
    for side in (-1, 1):
        m.slab([(-0.9, 0.2), (1.1, 0.2), (0.75, 1.3), (-0.1, 1.65), (-0.45, 1.5)], 0.35, (side * 1.02, 0, 0), "HULL", bevel=0.06)
        m.drum(0.3, 0.2, (side * 1.22, 0.05, 1.05), "PAINT", sides=6, axis="x")
        # Shells stand ready behind it.
        m.lathe([(0.27, 0.2), (0.27, 0.95), (0.15, 1.2), (0, 1.35)], (side * 0.42, 1.35, 0), ["HULL_DARK", "HULL", "HULL"], sides=6)
    m.box((0.5, 0.3, 0.22), (1.02, -0.5, 1.25), "LAMP")
    return m


def mortar_packed() -> Model:
    """On a sledge for the way: the tube lies flat on the folded plate. It is short and wide, where the packed gun is long."""
    m = Model("mortar_packed", "defences", 1000)
    mortar_tube(m)
    tilt(m, set(), (0, 1.1, 1.3), -90, 0)
    for side in (-1, 1):
        m.slab([(-2.3, 0.35), (-1.9, 0.02), (1.8, 0.02), (1.8, 0.24), (-1.8, 0.24), (-2.2, 0.5)], 0.26, (side * 1.0, 0, 0), "HULL", bevel=0.04)
        m.box((0.3, 1.9, 0.8), (side * 1.0, 0.3, 0.45), "HULL", bevel=0.05)
    m.box((2.9, 3.3, 0.25), (0, 0, 0.24), "HULL_DARK", bevel=0.05)
    m.tube([(-0.95, -2.2, 0.35), (0, -3.3, 0.75), (0.95, -2.2, 0.35)], 0.07, "ASH_DARK", sides=4)
    return m


def mortar_broken() -> Model:
    """The plate is cracked, and the tube has rolled off it."""
    m = Model("mortar_broken", "defences", 1000)
    mortar_tube(m)
    tilt(m, set(), (0.6, -1.0, 1.05), -28, -6)
    m.base(5.6, 5.6, height=0.35, cut=1.0)
    m.drum(1.7, 0.35, (0, 0, 0.35), "HULL", sides=12, bevel=0.07)
    m.slab([(-0.9, 0), (1.1, 0), (0.75, 1.1), (-0.1, 1.45), (-0.45, 1.3)], 0.35, (-1.3, 0.8, 0.65), "HULL", turn=25, bevel=0.06)
    m.rubble([(-1.9, -1.6, 1.0), (0.4, 2.0, 0.9)], "HULL_DARK", z=0.3)
    m.rubble([(1.9, 1.5, 0.8)], "PAINT", z=0.3)
    return m


def powder_mine() -> Model:
    """Buried up to its lid: a round lid with six short horns in a ring of loose earth. People could step over it."""
    m = Model("powder_mine", "defences", 300)
    m.lathe([(1.25, -0.4), (1.2, 0.02), (1.0, 0.22), (0.75, 0.1)], (0, 0, 0), "ASH", sides=10)
    m.lathe([(0.78, 0.0), (0.76, 0.28), (0.5, 0.42), (0.22, 0.46), (0, 0.46)], (0, 0, 0), ["HULL_DARK", "PAINT", "HULL", "HULL"], sides=10)
    for step in range(6):
        a = step * math.pi / 3
        m.drum(0.09, 0.3, (0.58 * math.cos(a), 0.58 * math.sin(a), 0.34), "HULL", sides=4, upper=0.05)
    m.drum(0.16, 0.12, (0, 0, 0.45), "LAMP", sides=6)
    return m


def mast(m: Model, low: float, high: float) -> None:
    """Three legs that lean together, with rungs between them."""
    def corner(way: int, z: float) -> Point:
        a, r = math.radians(90 + way * 120), 1.35 - 1.05 * z / 9
        return (r * math.cos(a), r * math.sin(a), z)

    for way in range(3):
        m.tube([corner(way, low), corner(way, high)], 0.15, "HULL", sides=4, caps=True)
        for step in range(3):
            z = low + (high - low) * (step + 0.4) / 3
            m.tube([corner(way, z), corner((way + 1) % 3, z + 0.9)], 0.07, "HULL_DARK", sides=3)


def watch_mast() -> Model:
    """Sees where slag will land. Its shape is a tall, thin mast with a wide head of three arms, each with an eye to the sky."""
    m = Model("watch_mast", "defences", 1500)
    m.base(3.7, 3.7, cut=0.6)
    m.box((1.1, 1.0, 1.0), (0, -1.15, 0.3), "HULL", bevel=0.08)
    m.box((0.7, 0.08, 0.3), (0, -1.68, 0.7), "LAMP")
    mast(m, 0.3, 8.0)
    m.drum(0.75, 0.5, (0, 0, 7.9), "HULL_DARK", sides=6, bevel=0.06)
    m.lathe([(0.5, 8.4), (0.5, 8.7), (0.3, 9.0), (0, 9.1)], (0, 0, 0), "LAMP", sides=8)
    for way in range(3):
        a = math.radians(-90 + way * 120)
        c, d = math.cos(a), math.sin(a)
        m.tube([(0.5 * c, 0.5 * d, 8.1), (2.1 * c, 2.1 * d, 8.35)], 0.17, "HULL", sides=4, caps=True)
        m.lathe([(0.25, 8.15), (0.75, 8.6), (0.75, 8.78), (0.6, 8.78), (0, 8.45)], (2.3 * c, 2.3 * d, 0), ["PAINT", "PAINT", "HULL", "ASH_DARK"], sides=8)
    return m


def watch_mast_broken() -> Model:
    """Snapped off low down. The head leans down from the stump with one arm left, in the air, and stays close, because neighbors may stand there."""
    m = Model("watch_mast_broken", "defences", 1500)
    mast(m, 4.4, 8.0)
    m.drum(0.75, 0.5, (0, 0, 7.9), "HULL_DARK", sides=6, bevel=0.06)
    m.tube([(-0.5, 0, 8.1), (-2.1, 0, 8.35)], 0.17, "HULL", sides=4, caps=True)
    m.lathe([(0.25, 8.15), (0.75, 8.6), (0.75, 8.78), (0.6, 8.78), (0, 8.45)], (-2.3, 0, 0), ["PAINT", "PAINT", "HULL", "ASH_DARK"], sides=8)
    tilt(m, set(), (-3.7, -2.5, 2.75), 35, -14)
    m.base(3.7, 3.7, cut=0.6)
    m.box((1.1, 1.0, 1.0), (0, -1.15, 0.3), "HULL", bevel=0.08)
    for way in range(3):
        a = math.radians(90 + way * 120)
        m.tube([(1.32 * math.cos(a), 1.32 * math.sin(a), 0.3), (1.1 * math.cos(a), 1.1 * math.sin(a), 2.0 - way * 0.4)], 0.15, "HULL", sides=4, caps=True)
    m.rubble([(1.2, 1.1, 0.7)], "PAINT", z=0.3)
    return m


# What needs or gives power in a fight.


def arc_column(m: Model, lit: bool, rings: tuple[float, ...]) -> None:
    """A tapered post with flat `rings` at these heights, each a little smaller than the one below it."""
    m.base(3.7, 3.7, cut=0.6)
    for way in range(4):
        m.buttress((1.05 * math.sin(math.radians(way * 90)), -1.05 * math.cos(math.radians(way * 90)), 0.3), way * 90, 1.3, deep=0.4, lean=0.45, wide=0.5)
    m.lathe([(0.95, 0.3), (0.8, 1.3), (0.5, 1.6), (0.36, 4.4), (0, 4.4)], (0, 0, 0), ["HULL", "HULL", "HULL_DARK", "HULL_DARK"], sides=8)
    for z in rings:
        r = 1.3 - 0.12 * z
        m.lathe([(0.45, z), (r, z), (r, z + 0.22), (0.45, z + 0.22)], (0, 0, 0), ["PAINT", "PAINT", "PAINT"], sides=10)
    m.box((0.7, 0.1, 0.3), (0, -1.47, 0.5), "LAMP" if lit else "ASH_DARK")


def arc_post() -> Model:
    """Stops machines around it. Its shape is a post with three flat rings and one wide hoop on top, a target sign from above."""
    m = Model("arc_post", "defences", 1500)
    arc_column(m, True, (2.0, 2.7, 3.4))
    for step in range(10):
        a, b = (2 * math.pi * k / 10 for k in (step, step + 1))
        m.slab([(1.8 * math.cos(a), 1.8 * math.sin(a)), (1.8 * math.cos(b), 1.8 * math.sin(b)), (1.42 * math.cos(b), 1.42 * math.sin(b)), (1.42 * math.cos(a), 1.42 * math.sin(a))],
               0.34, (0, 0, 4.5), "HULL", along="z", bevel=0)
    for way in range(3):
        a = math.radians(-90 + way * 120)
        m.tube([(0.2 * math.cos(a), 0.2 * math.sin(a), 4.2), (1.5 * math.cos(a), 1.5 * math.sin(a), 4.65)], 0.13, "HULL_DARK", sides=4)
    m.lathe([(0.3, 4.4), (0.55, 4.75), (0.4, 5.15), (0, 5.3)], (0, 0, 0), "LAMP", sides=8)
    return m


def arc_post_broken() -> Model:
    """The post has snapped over its first ring, and the hoop lies round its foot."""
    m = Model("arc_post_broken", "defences", 1500)
    arc_column(m, False, (2.0,))
    m.break_off((0, 0, 2.3), (0.4, 0.2, 1))
    before = set(m.whole.verts)
    m.lathe([(0.5, 0), (0.36, 2.2), (0, 2.2)], (0, 0, 0), "HULL_DARK", sides=8)
    m.lathe([(0.45, 1.0), (1.0, 1.0), (1.0, 1.22), (0.45, 1.22)], (0, 0, 0), "PAINT", sides=10)
    tilt(m, before, (0.8, -0.3, 0.95), -25, -6)
    for step in range(7):
        a, b = (2 * math.pi * (k + 3) / 10 for k in (step, step + 1))
        m.slab([(1.8 * math.cos(a), 1.8 * math.sin(a)), (1.8 * math.cos(b), 1.8 * math.sin(b)), (1.42 * math.cos(b), 1.42 * math.sin(b)), (1.42 * math.cos(a), 1.42 * math.sin(a))],
               0.34, (-0.4, 0.3, 0.32), "HULL", along="z", bevel=0)
    return m


MODELS = [
    beacon, beacon_broken, ground_gun_base, ground_gun_top, ground_gun_packed, ground_gun_broken, ground_gun_top_heavy, ground_gun_top_long, ground_gun_base_armored,
    slag_wall_low, slag_wall, slag_wall_cracked, slag_wall_broken, charge,
    mortar_base, mortar_top, mortar_packed, mortar_broken, powder_mine, watch_mast, watch_mast_broken, arc_post, arc_post_broken,
]
