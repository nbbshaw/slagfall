"""Deposits in the ground, and the goods that come out of them and the workshops.

A deposit has no base. Its parts reach DEEP metres below the ground instead, so that no gap
shows on a slope. A good is one load on a belt: at most 1.6 m wide and 1.5 m long.
"""

import math

import bmesh
from mathutils import Matrix

from kit import Model, Point

DEEP = 1.5
DEPOSIT = 1000
GOODS = 110
# A lathe with four sides makes a square, and this turns half its width into its radius.
SQUARE = math.sqrt(2)


def leaning(at: Point, turn: float, lean: float) -> Matrix:
    """A place whose upright leans over by `lean` degrees, towards the direction `turn`, where 0 is +X."""
    return Matrix.Translation(at) @ Matrix.Rotation(math.radians(turn), 4, "Z") @ Matrix.Rotation(math.radians(lean), 4, "Y")


def around(radius: float, angle: float) -> tuple[float, float]:
    return radius * math.cos(math.radians(angle)), radius * math.sin(math.radians(angle))


def loft(m: Model, rows: list[list[Point]], colours: list[str], *, closed: bool = False, place: Matrix | None = None) -> None:
    """A skin over rows of points, with one colour for each gap between two rows.

    Each row runs anticlockwise seen from above, and the first row is the outermost or lowest.
    """
    for colour, low, high in zip(colours, rows[:-1], rows[1:], strict=True):
        part = bmesh.new()
        ends = [[part.verts.new(point) for point in row] for row in (low, high)]
        for step in range(len(low) if closed else len(low) - 1):
            after = (step + 1) % len(low)
            part.faces.new([ends[0][step], ends[0][after], ends[1][after], ends[1][step]])
        bmesh.ops.remove_doubles(part, verts=part.verts[:], dist=1e-5)
        m.add(part, colour, place or Matrix.Identity(4))


def block(m: Model, size: Point, place: Matrix, colour: str, *, narrow: float = 1) -> None:
    """A block that can lean. It stands on `place`, and `narrow` scales the length of its upper side."""
    part = bmesh.new()
    bmesh.ops.create_cube(part, size=1)
    for corner in part.verts:
        x, y, z = corner.co
        corner.co = (x * size[0], y * size[1] * (narrow if z > 0 else 1), (z + 0.5) * size[2])
    m.add(part, colour, place)


# Deposits.


def girder(m: Model, path: list[tuple[float, float]], at: Point, turn: float, colour: str) -> None:
    """A bent steel channel. `path` is (along, height) for the middle of its floor, and its trough is dark."""
    wide, tall, thick = 0.75, 0.7, 0.24
    outline = [(-wide, 0), (-wide, tall), (thick - wide, tall), (thick - wide, thick),
               (wide - thick, thick), (wide - thick, tall), (wide, tall), (wide, 0)]
    rows = []
    for number, (x, z) in enumerate(path):
        before, after = path[max(number - 1, 0)], path[min(number + 1, len(path) - 1)]
        slope = math.atan2(after[1] - before[1], after[0] - before[0])
        rows.append([(x - up * math.sin(slope), side, z + up * math.cos(slope)) for side, up in outline])
    lines = [list(line) for line in zip(*rows)]
    place = leaning(at, turn, 0)
    loft(m, lines, [colour, colour, "ASH_DARK", "ASH_DARK", "ASH_DARK", colour, colour], place=place)
    # The torn ends.
    for row in (rows[0], rows[-1][::-1]):
        part = bmesh.new()
        part.faces.new([part.verts.new(point) for point in row])
        m.add(part, colour, place)


def deposit_metal() -> Model:
    """Old wreckage. Its signature is long bent girders that lie across each other, with torn plates between them."""
    m = Model("deposit_metal", "deposits", DEPOSIT)
    girder(m, [(-5.6, -1.2), (-3.4, 0.1), (1.6, 0.35), (4.6, 1.7)], (0, 0.9, 0), 24, "HULL")
    girder(m, [(-4.6, -1.2), (-2.6, 0.5), (1.4, 0.9), (4.2, -1.0)], (0.6, 0, 0), -52, "HULL")
    girder(m, [(-1.8, -1.4), (0, 0.2), (1.8, 1.5)], (-3.0, -3.0, 0), 200, "OLD_RUST")
    for x, y, wide, long, turn, lean, colour in (
            (3.4, -1.4, 3.2, 3.6, 15, 60, "HULL_DARK"), (-1.2, 3.4, 3.4, 3.2, 100, 62, "OLD_RUST"), 
            (-3.4, 0.2, 2.8, 3.2, 170, 58, "HULL_DARK")):
        block(m, (0.22, wide, long), leaning((x, y, 0), turn, lean) @ Matrix.Translation((0, 0, -1.2)), colour, narrow=0.75)
    return m


def shard(m: Model, x: float, y: float, radius: float, height: float, turn: float, lean: float) -> None:
    """A clean block of ice with a pale edge round its slanted top."""
    sides, slant = 4, radius * 0.4
    rows = []
    for size, z, tip in ((1, -DEEP, 0), (0.9, height, slant), (0.72, height + 0.14, slant * 0.8)):
        ring = [around(radius * size, step * 360 / sides) for step in range(sides)]
        rows.append([(a, b, z - tip * a / radius) for a, b in ring])
    rows.append([(0, 0, height + 0.16)] * sides)
    loft(m, rows, ["ASH_LIGHT", "HULL_LIGHT", "HULL"], closed=True, place=leaning((x, y, 0), turn, lean))


def deposit_ice() -> Model:
    """Ice. Its signature is a cluster of straight, clean blocks that stand up and lean apart."""
    m = Model("deposit_ice", "deposits", DEPOSIT)
    for x, y, radius, height, turn, lean in (
            (0.0, 1.3, 1.9, 1.45, 270, 14), (2.2, 0.1, 1.6, 1.6, 345, 48), (-2.2, 0.3, 1.6, 1.5, 195, 50),
            (0.2, -1.6, 1.5, 1.2, 275, 44), (2.7, 3.0, 1.1, 1.4, 35, 46), (-2.8, 3.1, 1.1, 1.4, 140, 42)):
        shard(m, x, y, radius, height, turn, lean)
    return m


def terrace(m: Model, x: float, y: float, radius: float, low: float, high: float, seed: int, colour: str, rim: str, hole: float = 0) -> None:
    """One flat, crusty step with an uneven edge and a thin rim. With `hole` it has a dark vent in the middle."""
    sides = 11
    wobble = [1 + 0.08 * math.sin(step * 2.4 + seed) + 0.04 * math.sin(step * 4.1 + seed * 2) for step in range(sides)]

    def ring(size: float, z: float) -> list[Point]:
        return [(x + a, y + b, z) for a, b in (around(size * wobble[step], step * 360 / sides) for step in range(sides))]

    rows = [ring(radius + 0.15, low), ring(radius, high), ring(radius - 0.22, high + 0.05)]
    colours = [colour, rim]
    if hole:
        rows += [ring(hole, high + 0.05), ring(hole * 0.6, high - 0.45), [(x, y, high - 0.45)] * sides]
        colours += [colour, "ASH_DARK", "ASH_DARK"]
    else:
        rows.append([(x, y, high + 0.05)] * sides)
        colours.append(colour)
    loft(m, rows, colours, closed=True)


def deposit_sulphur() -> Model:
    """A sulphur vent. Its signature is flat steps piled up off-centre, with a dark hole at the top."""
    m = Model("deposit_sulphur", "deposits", DEPOSIT)
    terrace(m, 0, 0, 5.0, -DEEP, 0.4, 1, "DUST", "HULL")
    terrace(m, 0.6, 0.7, 3.5, 0.3, 0.9, 4, "HULL_DARK", "HULL")
    terrace(m, 1.0, 1.2, 2.1, 0.8, 1.5, 2, "DUST", "HULL", hole=1.0)
    return m


def vein(m: Model, start: tuple[float, float], end: tuple[float, float], wide: float, tall: float) -> None:
    """A sharp ridge that gets lower and thinner until it dives into the ground, with a dark crack along its foot."""
    x, y = end[0] - start[0], end[1] - start[1]
    length = math.hypot(x, y)
    spine = [(start[0] + x * part, start[1] + y * part, size) for part, size in ((0, 1), (0.6, 0.8), (1, 0.15))]

    def line(aside: float, z: float) -> list[Point]:
        return [(px - y / length * wide * aside * size, py + x / length * wide * aside * size, z * size) for px, py, size in spine]

    crest = line(0, tall)
    loft(m, [line(-1.35, -DEEP), line(-0.8, 0.3), crest], ["ASH_DARK", "OLD_RUST"])
    loft(m, [crest, line(0.8, 0.3), line(1.35, -DEEP)], ["OLD_RUST", "ASH_DARK"])


def deposit_copper() -> Model:
    """Copper. Its signature is rust-red ridges that fork as they run outwards from a split rock, like a star."""
    m = Model("deposit_copper", "deposits", DEPOSIT)
    # Stained ground, so that the ridges stand out without colour too.
    m.drum(4.6, 0.1 + DEEP, (0, 0, -DEEP), "ASH_DARK", upper=4.3, sides=9)
    for angle, length, fork in ((12, 5.6, 32), (80, 5.0, -30), (150, 5.7, 28), (222, 5.3, -34), (292, 5.4, 30)):
        bend = around(length * 0.5, angle)
        far = around(length, angle - fork * 0.25)
        vein(m, around(0.6, angle), far, 1.15, 1.2)
        side = around(length * 0.92, angle + fork)
        vein(m, (bend[0] * 0.9, bend[1] * 0.9), side, 0.85, 0.85)
    # The rock has split in two, and copper shows in the crack.
    m.box((1.5, 2.8, 1.5 + DEEP), (-0.95, 0.1, -DEEP), "ASH_LIGHT", narrow=(0.55, 0.6), shift=(-0.1, 0.2), turn=20)
    m.box((1.4, 2.4, 1.2 + DEEP), (0.95, -0.1, -DEEP), "ASH_LIGHT", narrow=(0.5, 0.6), shift=(0.15, -0.2), turn=14)
    return m


def dune(m: Model, x: float, y: float, size: float, tall: float, turn: float) -> None:
    """A crescent with a long smooth back, a sharp crest and a steep hollow side."""
    steps = 8
    # From the outside in: how far from the middle at the thickest place, and how high.
    shape = ((1.06, -DEEP), (1, 0.02), (0.76, tall * 0.62), (0.5, tall), (0.45, tall - 0.04), (0.28, -DEEP))
    rows: list[list[Point]] = [[] for _ in shape]
    for step in range(steps + 1):
        angle = -110 + 220 * step / steps
        k = max(math.cos(math.radians(angle * 90 / 110)), 0)
        for row, (reach, z) in zip(rows, shape, strict=True):
            # Towards the two tips all the lines come together and trail away down the wind.
            px, py = around(size * (0.85 + (reach - 0.85) * k), angle)
            row.append((px - size * 0.5 * (1 - k) ** 2, py, z * k - 0.06 * (1 - k)))
    loft(m, rows, ["HULL", "HULL", "HULL", "HULL_LIGHT", "DUST"], place=leaning((x, y, 0), turn, 0))


def deposit_sand() -> Model:
    """Sand. Its signature is smooth crescent dunes that all face the same way."""
    m = Model("deposit_sand", "deposits", DEPOSIT)
    dune(m, -0.6, 1.4, 3.9, 1.5, -50)
    dune(m, -3.0, -3.4, 2.2, 0.95, -58)
    dune(m, 3.2, -3.3, 2.3, 1.0, -43)
    return m


def deposit_spent() -> Model:
    """What is left of any deposit. Its signature is a low, broken ring of spoil round a dark pit, open at the front."""
    m = Model("deposit_spent", "deposits", DEPOSIT)
    steps = 14
    rows: list[list[Point]] = [[], [], [], []]
    for step in range(steps + 1):
        angle = -42 + 264 * step / steps
        end = 0.35 if step in (0, steps) else 1
        bump = 0.85 + 0.4 * math.sin(step * 2.3)
        shape = ((5.4 + 0.3 * bump, -DEEP), (4.2 + 0.4 * bump, bump * end), (3.5, bump * end - 0.05), (2.6, 0.1))
        for row, (radius, z) in zip(rows, shape, strict=True):
            row.append((*around(radius, angle), z))
    loft(m, rows, ["DUST", "ASH_LIGHT", "ASH_DARK"])
    # The floor of the pit ends in a straight line at the opening, so that the ring looks dug open.
    m.slab([(x, y) for x, y, _ in rows[-1]], DEEP + 0.1, (0, 0, -DEEP), "ASH_DARK", along="z")
    return m


# Goods.


def load_metal() -> Model:
    """A stack of bars, as in the metal icon."""
    m = Model("load_metal", "goods", GOODS, sharp=True)
    bar = [(-0.36, 0), (0.36, 0), (0.24, 0.34), (-0.24, 0.34)]
    for x, z in ((-0.38, 0), (0.38, 0), (0, 0.34)):
        m.slab([(x + a, z + b) for a, b in bar], 1.3, (0, 0, 0), "HULL", along="y", top="HULL")
    return m


def load_plate() -> Model:
    """One repair plate for a shield, flat on the belt: a wide square with cut corners and a raised middle, like no other load."""
    m = Model("load_plate", "goods", GOODS, sharp=True)
    outline = [(0.45, -0.75), (0.75, -0.45), (0.75, 0.45), (0.45, 0.75), (-0.45, 0.75), (-0.75, 0.45), (-0.75, -0.45), (-0.45, -0.75)]
    m.slab(outline, 0.18, (0, 0, 0), "HULL", along="z")
    m.box((0.8, 0.8, 0.12), (0, 0, 0.18), "PAINT", narrow=(0.8, 0.8))
    return m


def load_sulphur() -> Model:
    """An open, square crate of angular lumps."""
    m = Model("load_sulphur", "goods", GOODS, sharp=True)
    m.lathe([(0.74 * SQUARE, 0), (0.74 * SQUARE, 0.5), (0.6 * SQUARE, 0.5), (0.6 * SQUARE, 0.3), (0, 0.3)], (0, 0, 0),
            ["HULL_DARK", "HULL_DARK", "ASH_DARK", "ASH_DARK"], sides=4)
    for x, y, size, turn in ((-0.27, 0.26, 0.55, 20), (0.28, 0.24, 0.5, 65), (-0.24, -0.28, 0.5, 40), (0.27, -0.27, 0.56, 10)):
        m.box((size, size * 0.85, 0.48), (x, y, 0.31), "HULL", narrow=(0.45, 0.4), shift=(0.05, -0.04), turn=turn)
    return m


def load_powder() -> Model:
    """Three round barrels."""
    m = Model("load_powder", "goods", GOODS, sharp=True)
    for x, y in ((-0.38, 0.34), (0.38, 0.34), (0, -0.34)):
        m.lathe([(0.37, 0), (0.37, 0.8), (0, 0.8)], (x, y, 0), ["HULL", "PAINT"], sides=8)
    return m


def load_copper() -> Model:
    """Rust-red nuggets that point outwards, like the veins they come from."""
    m = Model("load_copper", "goods", GOODS, sharp=True)
    for number in range(5):
        angle = 90 + number * 72
        x, y = around(0.42, angle)
        m.box((0.62, 0.42, 0.42), (x, y, 0), "OLD_RUST", narrow=(0.5, 0.4), shift=(-0.08, 0), turn=angle)
    m.box((0.5, 0.5, 0.5), (0, 0, 0.28), "OLD_RUST", narrow=(0.4, 0.4), turn=20)
    return m


def load_cable() -> Model:
    """A reel of copper cable that lies flat: a ring with a hole."""
    m = Model("load_cable", "goods", GOODS, sharp=True)
    m.lathe([(0.74, 0), (0.74, 0.14), (0.62, 0.14), (0.66, 0.6), (0.3, 0.6), (0.3, 0.1), (0, 0.1)], (0, 0, 0),
            ["HULL", "HULL", "OLD_RUST", "OLD_RUST", "ASH_DARK", "ASH_DARK"], sides=9)
    return m


def load_sand() -> Model:
    """A smooth heap in a round tray."""
    m = Model("load_sand", "goods", GOODS, sharp=True)
    m.lathe([(0.66, 0), (0.75, 0.16), (0.66, 0.2), (0, 0.9)], (0, 0, 0), ["HULL_DARK", "HULL_DARK", "HULL"], sides=10)
    return m


def load_glass() -> Model:
    """Upright panes in a rack, seen as thin pale lines."""
    m = Model("load_glass", "goods", GOODS, sharp=True)
    m.box((1.5, 1.4, 0.16), (0, 0, 0), "HULL_DARK")
    for number in range(4):
        m.box((1.3, 0.1, 0.68), (0, -0.48 + number * 0.32, 0.12), "ASH_LIGHT", top="HULL_LIGHT")
    for side in (-1, 1):
        m.box((0.12, 1.3, 0.3), (side * 0.7, 0, 0.12), "HULL_DARK")
    return m


def load_motor() -> Model:
    """A lying cylinder with square fins and a shaft."""
    m = Model("load_motor", "goods", GOODS, sharp=True)
    m.drum(0.42, 1.0, (0, 0.2, 0.42), "HULL", axis="y", sides=8)
    for y in (-0.1, 0.2, 0.5):
        m.box((1.3, 0.13, 0.84), (0, y, 0), "HULL_DARK", top="PAINT")
    m.drum(0.16, 0.5, (0, -0.5, 0.42), "HULL_LIGHT", axis="y", sides=4)
    return m


def load_optic() -> Model:
    """A big round lens that leans back on a frame."""
    m = Model("load_optic", "goods", GOODS, sharp=True)
    m.box((1.4, 1.1, 0.14), (0, 0.05, 0), "HULL_DARK")
    # The lens: a pale ring round dark, bulging glass.
    rows = [[(*around(radius, step * 36), z) for step in range(10)] for radius, z in ((0.68, 0), (0.68, 0.2), (0.5, 0.2), (0, 0.32))]
    loft(m, rows, ["HULL_DARK", "HULL", "ASH_DARK"], closed=True, place=leaning((0, 0, 0.34), 270, 30))
    for side in (-1, 1):
        m.box((0.16, 0.3, 0.6), (side * 0.5, 0.36, 0.1), "PAINT")
    return m


def load_ice() -> Model:
    """One clean block with pale edges."""
    m = Model("load_ice", "goods", GOODS, sharp=True)
    m.lathe([(0.7 * SQUARE, 0), (0.7 * SQUARE, 0.66), (0.62 * SQUARE, 0.77), (0, 0.77)], (0, 0, 0),
            ["ASH_LIGHT", "HULL_LIGHT", "ASH_LIGHT"], sides=4)
    return m


MODELS = [deposit_metal, deposit_ice, deposit_sulphur, deposit_copper, deposit_sand, deposit_spent,
          load_metal, load_sulphur, load_powder, load_copper, load_cable, load_sand, load_glass, load_motor, load_optic, load_ice, load_plate]
