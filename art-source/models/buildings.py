"""Buildings that belong to the player's company."""

import math
from itertools import pairwise

import bmesh
from mathutils import Matrix, Vector
from kit import FOOTING, Model, Point


def assembly_shop(lit: int = 1) -> Model:
    """A hall with a saw-tooth roof, two round tanks and one chimney. Makes motors and optics.

    `lit` says how many roof windows have light: 1 for a new building, 3 once people live there.
    """
    m = Model("assembly_shop", "buildings", 2500)
    m.base(11.6, 11.6, cut=1.4)
    # The hall. Its roof is what tells it apart from far away.
    m.leaning((7.0, 6.8, 3.0), (-1.9, 1.7, 0.3), lean=0.92, ribs=(0, 3))
    for step in range(3):
        y = -0.35 + step * 2.05
        m.slab([(y - 1.0, 3.2), (y + 1.0, 3.2), (y + 1.0, 3.5), (y - 0.75, 5.0), (y - 1.0, 5.0)], 6.2, (-1.9, 0, 0), "HULL", top="HULL_DARK")
        m.scraped = True
        m.box((6.3, 0.3, 0.14), (-1.9, y - 0.88, 4.98), "HULL", bevel=0)
        m.scraped = False
        for x in (-4.6, -1.9, 0.8):
            m.slab([(y + 1.02, 3.45), (y + 1.02, 3.7), (y - 0.78, 5.22), (y - 0.78, 4.97)], 0.3, (x, 0, 0), "HULL_DARK")
        if step == 1:
            m.slab([(y + 0.75, 3.7), (y + 0.75, 3.82), (y - 0.45, 4.84), (y - 0.45, 4.72)], 1.4, (-1.9, 0, 0), "PAINT")
        m.box((5.2, 0.12, 0.6), (-1.9, y - 1.02, 4.0), "LAMP" if step < lit else "ASH_DARK")
    # Where goods come in: a wide door under a hood.
    m.box((3.0, 1.6, 2.2), (-1.9, -2.1, 0.3), "HULL", bevel=0.15)
    m.box((2.0, 0.2, 1.3), (-1.9, -2.85, 0.35), "ASH_DARK")
    m.box((2.0, 0.24, 0.22), (-1.9, -2.86, 1.75), "HULL")
    # Tanks.
    for y, radius, height in ((-3.0, 1.75, 2.9), (1.0, 1.75, 3.7)):
        middle, band = height * 0.5, radius + 0.12
        m.lathe([(radius, 0.3), (radius, middle), (band, middle), (band, middle + 0.4), (radius, middle + 0.4),
                 (radius, height), (radius * 0.55, height + 0.55), (0, height + 0.7)],
                (3.6, y, 0), ["HULL", "HULL_DARK", "HULL_DARK", "HULL_DARK", "HULL", "HULL_DARK", "HULL_DARK"], sides=10)
        m.ribs([(radius + 0.05, 0.3), (radius + 0.05, height), (radius * 0.6, height + 0.55)], (3.6, y, 0), 5, 0.18, start=18)
    # The chimney, with a dark mouth.
    m.lathe([(1.15, 0.3), (0.85, 1.6), (0.62, 7.0), (0.8, 7.0), (0.8, 7.7), (0.5, 7.7), (0.5, 7.2), (0, 7.2)], (3.5, 4.3, 0),
            ["HULL_DARK", "HULL", "PAINT", "PAINT", "HULL", "ASH_DARK", "ASH_DARK"], sides=8)
    m.ribs([(1.2, 0.3), (0.9, 1.6), (0.66, 6.9)], (3.5, 4.3, 0), 4, 0.14, start=45)
    # Pipes from the hall to the tanks and on to the chimney.
    m.tube([(1.2, -0.2, 2.3), (2.4, -0.2, 2.3), (2.4, -1.6, 2.3), (3.0, -2.2, 2.3)], 0.24, "HULL_DARK")
    m.tube([(1.2, 3.6, 2.6), (2.2, 3.6, 2.6), (2.8, 4.1, 2.6)], 0.32, "HULL_DARK")
    m.tube([(3.6, -3.0, 3.2), (3.6, -3.0, 4.6), (3.6, 1.0, 4.6), (3.6, 1.0, 4.0)], 0.2, "HULL")
    # Crates.
    m.box((1.2, 1.2, 0.9), (-4.6, -3.9, 0.3), "HULL", top="PAINT", turn=12, bevel=0)
    m.box((0.9, 0.9, 0.7), (-3.3, -4.6, 0.3), "HULL", turn=-18, bevel=0)
    return m


def assembly_shop_broken() -> Model:
    """The same building after a hit: the roof is torn off and the chimney has snapped."""
    m = assembly_shop(lit=0)
    m.name = "assembly_shop_broken"
    m.break_off((0, 0, 2.9), (0.35, -0.25, 1))
    m.rubble([(-4.3, -4.0, 1.5), (0.6, -4.2, 1.2), (4.2, -0.9, 1.4)], "HULL_DARK", z=0.3)
    m.tube([(0.9, -5.0, 0.7), (4.6, -4.4, 0.8)], 0.55, "PAINT", sides=8, caps=True)
    return m


# From here on, each building fills 2 by 2 tiles and is 7.6 m across. A belt meets it in the middle of the front.
WIDE = 7.6


def spot(degrees: float, radius: float, z: float) -> tuple[float, float, float]:
    """A point on a circle round the origin. The front is at -90 degrees."""
    return (radius * math.cos(math.radians(degrees)), radius * math.sin(math.radians(degrees)), z)


def hoop(m: Model, outer: float, inner: float, thick: float, at: tuple[float, float, float], colour: str,
         *, along: str = "y", parts: int = 10, keep: range | None = None) -> None:
    """A flat ring made of straight parts. `keep` picks the parts that are still there on a broken one."""
    for part in keep or range(parts):
        a, b = (2 * math.pi * (part + step) / parts for step in (0, 1))
        m.slab([(outer * math.cos(a), outer * math.sin(a)), (outer * math.cos(b), outer * math.sin(b)),
                (inner * math.cos(b), inner * math.sin(b)), (inner * math.cos(a), inner * math.sin(a))], thick, at, colour, along=along)


def gate(m: Model, wall: float, lit: bool, *, height: float = 2.5) -> None:
    """The hood where a belt goes in, from the front edge back to `wall`, with one lit strip over the wide, dark door."""
    front = -3.5
    middle, deep = (front + wall) / 2, wall - front
    for side in (-1, 1):
        m.box((0.55, deep, height), (side * 1.68, middle, 0.3), "HULL")
    m.box((3.9, deep + 0.1, 0.45), (0, middle, height + 0.3), "HULL", top="HULL_DARK")
    m.box((2.8, 0.2, height - 0.1), (0, front + 0.5, 0.33), "ASH_DARK")
    m.box((2.8, 0.75, 0.06), (0, front + 0.05, 0.3), "ASH_DARK")
    m.box((2.3, 0.12, 0.34), (0, front - 0.08, height + 0.34), "LAMP" if lit else "ASH_DARK")


def pit(m: Model, outer: float, inner: float) -> None:
    """The ring a drill stands on, round an open hole, and the chute that drops what it digs on a belt."""
    # The hole is a dark floor just above the ground, because the land under a building is not cut open.
    m.lathe([(outer, -FOOTING), (outer, 0.0), (outer, 0.4), (outer - 0.12, 0.52), (inner + 0.1, 0.52), (inner, 0.44), (inner - 0.15, 0.12), (0, 0.12)],
            (0, 0, 0), ["HULL_DARK", "HULL_DARK", "HULL", "HULL_DARK", "HULL", "ASH_DARK", "ASH_DARK"], sides=10)
    m.bolts(10, (outer + inner) / 2, 0.52, 0.16)
    # The trough slopes down to just above the belt.
    m.slab([(-3.8, -0.6), (-1.5, -0.6), (-1.5, 1.35), (-3.8, 0.7)], 1.9, (0, 0, 0), "HULL_DARK", top="ASH_DARK")
    for side in (-1, 1):
        m.slab([(-3.75, -0.6), (-1.4, -0.6), (-1.4, 1.75), (-3.75, 1.1)], 0.3, (side * 1.1, 0, 0), "HULL", bevel=0.07)
        for y in (-3.3, -2.2):
            m.box((0.22, 0.3, 1.1 + (y + 3.75) * 0.27), (side * 1.32, y, 0), "PAINT", bevel=0.05)
    for y in (-3.1,):
        m.drum(0.13, 1.9, (0, y, 0.75 + (y + 3.8) * 0.283), "HULL", sides=6, axis="x")


def screw(m: Model, size: float, low: float, high: float, turns: float) -> None:
    """A drill bit: a steel cone with a broad blade that winds round it down to the point."""
    m.lathe([(0, low), (0.5 * size, low + 0.9), (0.62 * size, high), (0, high)], (0, 0, 0), "HULL_DARK", sides=12)
    steps = round(turns * 12)
    part, rows = bmesh.new(), []
    for step in range(steps + 1):
        share = step / steps
        a = share * turns * 2 * math.pi
        out = size * (0.3 + 0.9 * min(share * 1.8, 1))
        z = low + 0.15 + (high - low - 0.4) * share
        rows.append([part.verts.new((r * math.cos(a), r * math.sin(a), z + up)) for r, up in ((0.1, 0.24), (out, 0.17), (out, 0), (0.1, -0.12))])
    for one, two in pairwise(rows):
        for k in range(3):
            part.faces.new([one[k], one[k + 1], two[k + 1], two[k]])
    bmesh.ops.recalc_face_normals(part, faces=part.faces[:])
    m.add(part, "PAINT", Matrix.Identity(4))


def bit(m: Model, size: float, tip: float) -> None:
    screw(m, size, tip, tip + 2.9, 2.6)


def tripod_leg(m: Model, way: float, bolted: bool) -> None:
    """A square beam from its foot up to the point, with a foot plate, a collar and a piston on its inner side."""
    m.box((1.35, 1.35, 0.75 + FOOTING), spot(way, 2.9, -FOOTING), "HULL_DARK", turn=way, bevel=0.12)
    x, y, _ = spot(way, 2.9, 0)
    for dx, dy in ((0.48, 0.48), (0.48, -0.48), (-0.48, 0.48), (-0.48, -0.48)) if bolted else ():
        c, d = math.cos(math.radians(way)), math.sin(math.radians(way))
        m.drum(0.11, 0.1, (x + dx * c - dy * d, y + dx * d + dy * c, 0.75), "HULL", sides=6)
    foot, top = Vector(spot(way, 2.9, 0.6)), Vector(spot(way, 0.3, 6.6))

    def along(share: float) -> Point:
        return tuple(foot.lerp(top, share))

    m.tube([along(0), along(1)], 0.48, "HULL", sides=4, bevel=0.12)
    m.tube([along(0.0), along(0.15)], 0.66, "HULL_DARK", sides=4, caps=True, bevel=0.08)
    m.tube([along(0.52), along(0.6)], 0.62, "HULL_DARK", sides=4, caps=True, bevel=0.07)
    inner = Vector(spot(way, -0.55, 0.0))
    m.tube([tuple(Vector(along(0.16)) + inner), tuple(Vector(along(0.36)) + inner)], 0.2, "HULL_DARK", sides=8, caps=True)
    m.tube([tuple(Vector(along(0.36)) + inner), tuple(Vector(along(0.56)) + inner * 0.8)], 0.1, "HULL_LIGHT", sides=6)


def drill(lit: bool = True, *, bolted: bool = True) -> Model:
    """Digs any deposit. Its shape is a tripod that comes to a point over a round hole, with a great screw hanging in it.

    An upgraded one leaves out the bolts on its feet (`bolted`), to stay within its triangles.
    """
    m = Model("drill", "buildings", 2500)
    pit(m, 3.0, 2.1)
    for way in (-28, 90, 208):
        tripod_leg(m, way, bolted)
    # The head: a heavy hood with its corners cut off, painted, with one lit strip.
    m.slab([(-1.05, -1.5), (1.05, -1.5), (1.5, -1.05), (1.5, 1.05), (1.05, 1.5), (-1.05, 1.5), (-1.5, 1.05), (-1.5, -1.05)], 0.35, (0, 0, 5.35), "HULL", along="z", bevel=0.07)
    m.box((2.65, 2.65, 1.2), (0, 0, 5.68), "PAINT", narrow=(0.66, 0.66), bevel=0.2)
    m.box((1.55, 1.55, 0.5), (0, 0, 6.82), "HULL_DARK", narrow=(0.8, 0.8), bevel=0.1)
    m.box((1.35, 0.16, 0.6), (0, -1.36, 5.72), "HULL_DARK", bevel=0.03)
    m.box((1.12, 0.12, 0.4), (0, -1.44, 5.82), "LAMP" if lit else "ASH_DARK")
    for side in (-1, 1):
        m.slab([(-1.5, 5.6), (-1.3, 5.6), (-0.78, 6.95), (0.78, 6.95), (1.3, 5.6), (1.5, 5.6), (0.95, 7.12), (-0.95, 7.12)], 0.28, (side * 0.62, 0, 0), "HULL_DARK", bevel=0.05)
    m.drum(0.26, 2.2, (0, 0, 4.4), "HULL_LIGHT", sides=8)
    # The motor hangs from the head, with cooling ribs on its sides.
    m.box((1.55, 1.45, 1.35), (0, 0, 3.75), "HULL_DARK", bevel=0.16)
    for z in (4.0, 4.3, 4.6):
        for side in (-1, 1):
            m.box((0.12, 1.1, 0.14), (side * 0.82, 0, z), "HULL", bevel=0.03)
    m.drum(0.62, 0.35, (0, 0, 3.45), "HULL", sides=8, bevel=0.07)
    # A cabinet on the ring, with a cable up to the motor.
    m.box((0.95, 0.75, 1.3), (-2.45, 0.75, 0.45), "HULL", turn=65, bevel=0.09)
    m.box((0.6, 0.1, 0.5), (-2.05, 0.53, 0.95), "ASH_DARK", turn=65)
    m.tube([(-2.4, 0.8, 1.7), (-2.0, 0.7, 2.6), (-1.3, 0.4, 3.5), (-0.7, 0.2, 4.0)], 0.09, "ASH_DARK", sides=5)
    bit(m, 1.3, 0.55)
    return m


def drill_broken() -> Model:
    """The tripod has fallen over: three stumps, and the mast lies across the ring."""
    m = drill(lit=False)
    m.name = "drill_broken"
    m.break_off((0, 0, 1.6), (0.3, 0.2, 1))
    m.tube([(-3.6, 1.9, 0.8), (2.6, -0.9, 1.5)], 0.42, "HULL", caps=True)
    m.tube([(-2.9, 2.9, 0.7), (2.7, -0.7, 1.6)], 0.42, "HULL", caps=True)
    m.drum(0.75, 0.9, (2.9, -0.9, 1.0), "PAINT", upper=0.55, sides=8, axis="x", turn=-25)
    m.rubble([(1.9, 1.9, 1.5), (-2.3, -1.5, 1.3), (-0.4, 0.4, 1.2)], "HULL_DARK", z=0.45)
    return m


def drill_faster() -> Model:
    """First upgrade: a big motor lies across the point of the tripod, like a hammer."""
    m = drill()
    m.name = "drill_faster"
    motor(m, 0, 1.7)
    motor(m, 180, 1.7)
    return m


def motor(m: Model, way: float, long: float) -> None:
    """A motor that sticks out from the top of the drill."""
    x, y, z = spot(way, long / 2 + 0.3, 6.6)
    m.drum(0.95, long, (x, y, z), "HULL", sides=8, axis="x", turn=way, bevel=0)
    x, y, z = spot(way, long + 0.4, 6.6)
    m.drum(1.12, 0.45, (x, y, z), "PAINT", sides=8, axis="x", turn=way, bevel=0)


def drill_fastest() -> Model:
    """Second upgrade: three long motors between the legs, a star from above."""
    m = drill(bolted=False)
    m.name = "drill_fastest"
    for way in (31, 149, 270):
        motor(m, way, 2.5)
    return m


def drill_armoured() -> Model:
    """Second upgrade: thick plates close the tripod to a blunt pyramid. Only the front is open, for the chute."""
    m = drill(bolted=False)
    m.name = "drill_armoured"
    motor(m, 0, 1.2)
    motor(m, 180, 1.2)
    for way in (31, 149, 213, 327):
        x, y, _ = spot(way, 3.3, 0)
        m.slab([(-0.35, -FOOTING), (0.35, -FOOTING), (0.35, 1.2), (-1.7, 5.4), (-2.3, 5.4), (-0.35, 1.2)], 2.9 if way < 180 else 1.5,
               (x, y, 0), "HULL", top="HULL_DARK", turn=way - 90, bevel=0)
    return m


def deep_drill(lit: bool = True) -> Model:
    """Digs slowly for ever. The drill's big sister: four thick legs hold up a heavy motor house, so it is widest at the top."""
    m = Model("deep_drill", "buildings", 2500)
    pit(m, 3.3, 2.2)
    for x in (-1, 1):
        for y in (-1, 1):
            m.box((1.5, 1.5, 0.75 + FOOTING), (x * 2.9, y * 2.6, -FOOTING), "HULL_DARK")
            m.box((1.15, 1.15, 4.2), (x * 2.9, y * 2.6, 0.7), "HULL", shift=(-x * 0.9, -y * 1.1), narrow=(0.85, 0.85), bevel=0.14)
    # The motor house, with a great drum across it.
    m.leaning((5.7, 4.5, 1.6), (0, 0, 4.6), lean=0.8, ribs=(0, 2))
    m.box((3.4, 0.14, 0.5), (0, -2.17, 4.72), "PAINT")
    m.drum(1.25, 4.0, (0, 0.2, 6.2), "HULL", sides=8, axis="x")
    for x in (-1.9, 0, 1.9):
        m.drum(1.45, 0.5, (x, 0.2, 6.2), "HULL_DARK" if x else "PAINT", sides=8, axis="x")
    m.box((3.0, 0.3, 0.42), (0, -2.0, 5.4), "LAMP" if lit else "ASH_DARK")
    m.drum(0.75, 3.0, (0, 0, 2.2), "HULL_DARK", sides=8)
    bit(m, 1.7, 0.6)
    return m


def deep_drill_broken() -> Model:
    """The legs have given way on one side, and the motor lies in front of the hole."""
    m = deep_drill(lit=False)
    m.name = "deep_drill_broken"
    m.break_off((0, 0, 2.3), (0.45, -0.2, 1))
    m.box((3.4, 2.6, 1.3), (1.3, 0.9, 0.5), "HULL", top="ASH_DARK", turn=28, narrow=(0.8, 0.9), shift=(0.4, 0.2))
    m.drum(1.15, 2.6, (-1.7, -1.6, 1.3), "HULL", sides=10, axis="x", turn=-35)
    m.drum(1.35, 0.5, (-2.5, -1.05, 1.3), "PAINT", sides=10, axis="x", turn=-35)
    m.rubble([(2.6, -2.3, 1.7), (-2.6, 2.2, 1.6), (0.7, -1.9, 1.1)], "HULL_DARK", z=0.45)
    return m


def metal_drill(lit: bool = True) -> Model:
    """Digs metal, the first drill a player builds. Its shape is a wide, low bridge with two bits side by side, where `drill` is a tripod with one."""
    m = Model("metal_drill", "buildings", 2500)
    pit(m, 3.0, 2.1)
    for side in (-1, 1):
        # Each end of the bridge stands on a leg that is wide at the foot, seen from the side.
        m.box((1.2, 4.6, 0.6 + FOOTING), (side * 3.1, 0, -FOOTING), "HULL_DARK", bevel=0.08)
        m.slab([(-2.1, 0.6), (2.1, 0.6), (1.1, 3.9), (-1.1, 3.9)], 0.8, (side * 3.1, 0, 0), "HULL", bevel=0.1)
        m.box((0.12, 1.3, 1.5), (side * 3.53, 0, 1.3), "HULL_DARK", bevel=0.03)
    # The bridge, with a painted stripe at each end.
    m.box((7.3, 1.9, 0.9), (0, 0, 3.7), "HULL", narrow=(0.96, 0.8), bevel=0.12)
    for side in (-1, 1):
        m.box((0.7, 1.96, 0.94), (side * 3.05, 0, 3.72), "PAINT", narrow=(0.96, 0.82), bevel=0.05)
    m.box((1.5, 0.14, 0.4), (0, -0.96, 3.9), "LAMP" if lit else "ASH_DARK")
    for side in (-1, 1):
        # A round motor on the bridge over each bit, one a little higher, as if they take turns.
        x, z = side * 1.25, 4.55 + 0.25 * side
        m.drum(1.1, 0.4, (x, 0, 4.5), "HULL_DARK", sides=8)
        m.drum(0.95, 1.1, (x, 0, z), "HULL", upper=0.85, sides=8, bevel=0.08)
        m.drum(0.6, 0.3, (x, 0, z + 1.1), "PAINT", sides=8)
        m.drum(0.5, 1.5, (x, 0, 2.3), "HULL_DARK", sides=8)
        before = set(m.whole.verts)
        bit(m, 0.9, 0.55)
        for corner in m.whole.verts:
            if corner not in before:
                corner.co.x += x
    return m


def metal_drill_broken() -> Model:
    """The bridge has dropped at one end and lies across the hole, with one motor beside it."""
    m = metal_drill(lit=False)
    m.name = "metal_drill_broken"
    m.break_off((0, 0, 1.9), (0.35, 0.15, 1))
    m.slab([(-3.0, 2.2), (-3.0, 3.1), (2.9, 1.35), (2.9, 0.45)], 1.6, (0, 0.2, 0), "HULL", along="y", bevel=0.1)
    m.slab([(1.9, 0.68), (1.9, 1.72), (2.6, 1.5), (2.6, 0.46)], 1.68, (0, 0.2, 0), "PAINT", along="y", bevel=0.03)
    m.drum(0.95, 1.1, (0.9, -2.2, 1.1), "HULL", upper=0.85, sides=8, axis="x", turn=-25)
    m.rubble([(2.6, 2.4, 1.2), (-2.3, -1.9, 1.3), (-0.7, 2.1, 0.9)], "HULL_DARK", z=0.45)
    return m


def powder_yard(m: Model) -> None:
    """The floor and the thick, sloping walls that throw a blast upwards. They leave the front open."""
    m.base(WIDE, WIDE, cut=0.7)
    for turn, long in ((0, 5.4), (90, 6.2), (-90, 6.2)):
        away = 3.55
        x, y = -math.sin(math.radians(turn)) * away, math.cos(math.radians(turn)) * away
        m.slab([(0.15, 0.3), (-1.15, 0.3), (-0.75, 1.9), (-0.35, 1.9)], long, (x, y, 0), "HULL", turn=turn, bevel=0.1)
        m.scraped = True
        m.slab([(-0.3, 1.86), (-0.8, 1.86), (-0.8, 1.98), (-0.3, 1.98)], long - 0.1, (x, y, 0), "HULL", turn=turn, bevel=0)
        m.scraped = False
        for step in (-1, 0, 1):
            along = step * (long / 2 - 0.6)
            c, d = math.cos(math.radians(turn)), math.sin(math.radians(turn))
            m.slab([(0.24, 0.3), (-0.3, 0.3), (-0.6, 2.12), (-0.24, 2.12)], 0.42, (x + along * c, y + along * d, 0), "HULL_DARK", turn=turn, bevel=0.06)


def workshop_powder(lit: bool = True) -> Model:
    """Grinds sulphur into blast powder. Its shape is one huge, open funnel over low blast walls."""
    m = Model("workshop_powder", "buildings", 2500)
    powder_yard(m)
    # The mill house: walls that slope in, ribs on the corners, and a cut-off roof under the funnel.
    m.box((4.5, 4.3, 2.5), (0, 0.35, 0.3), "HULL", narrow=(0.84, 0.84), bevel=0.22)
    m.box((3.7, 3.5, 0.45), (0, 0.35, 2.78), "HULL_DARK", narrow=(0.75, 0.75), bevel=0.1)
    for side in (-1, 1):
        for y in (-1.0, 0.35, 1.7):
            m.buttress((side * 2.2, y, 0.3), side * 90, 2.45, deep=0.28, lean=0.3, wide=0.4)
    gate(m, -1.5, lit, height=2.3)
    m.slab([(-3.75, 2.62), (-1.5, 3.2), (-1.5, 3.42), (-3.75, 2.84)], 4.1, (0, 0, 0), "HULL", bevel=0.05)
    m.scraped = True
    m.slab([(-3.8, 2.6), (-3.62, 2.65), (-3.62, 2.94), (-3.8, 2.9)], 4.15, (0, 0, 0), "HULL", bevel=0)
    m.scraped = False
    m.slab([(-3.3, 2.9), (-2.1, 3.21), (-2.1, 3.33), (-3.3, 3.02)], 1.5, (0.9, 0, 0), "PAINT", bevel=0.03)
    # The funnel has eight flat sides, a rib on each corner and a pale rim.
    at = (0, 0.6, 0)
    m.lathe([(1.2, 2.9), (1.0, 3.35), (1.05, 3.55), (2.75, 5.45), (2.85, 5.5), (2.85, 6.0), (2.78, 6.1), (2.45, 6.1), (2.35, 5.95), (0.8, 4.3), (0, 4.3)], at,
            ["HULL_DARK", "HULL_DARK", "HULL", "HULL_DARK", "PAINT", "HULL", "HULL", "ASH_DARK", "ASH_DARK", "ASH_DARK"], sides=8)
    for step in range(8):
        a = (step + 0.5) * math.pi / 4
        c, d = math.cos(a), math.sin(a)
        m.tube([(1.08 * c, 0.6 + 1.08 * d, 3.4), (2.82 * c, 0.6 + 2.82 * d, 5.4), (2.88 * c, 0.6 + 2.88 * d, 5.95)], 0.15, "HULL_DARK", sides=4)
    m.tube([(2.2, 2.6, 0.3), (2.2, 2.6, 3.4), (1.3, 1.7, 3.9)], 0.2, "HULL_DARK", sides=6)
    # A ladder up to the funnel, for people.
    for side in (-0.28, 0.28):
        m.tube([(-1.75 + side, -1.62, 2.7), (-1.75 + side, -1.35, 5.5)], 0.05, "HULL", sides=4)
    return m


def mill(m: Model, x: float) -> None:
    """A round mill in a front corner of the powder workshop. It is what makes it faster."""
    m.lathe([(0.95, -0.5), (0.95, 3.6), (1.1, 3.6), (1.1, 4.1), (0.5, 4.7), (0, 4.7)], (x, -2.55, 0),
            ["HULL_DARK", "HULL_DARK", "PAINT", "HULL", "HULL_DARK"], sides=8)
    m.ribs([(0.98, 0.3), (0.98, 3.6)], (x, -2.55, 0), 4, 0.14, start=22.5)


def workshop_powder_faster() -> Model:
    """First upgrade: a round mill in each front corner."""
    m = workshop_powder()
    m.name = "workshop_powder_faster"
    mill(m, -2.75)
    mill(m, 2.75)
    return m


def workshop_powder_double() -> Model:
    """Second upgrade, for two batches at once: two funnels side by side, and the mills."""
    m = Model("workshop_powder_double", "buildings", 2500)
    powder_yard(m)
    m.leaning((5.0, 4.4, 2.5), (0, 0.4, 0.3), ribs=(0, 3))
    gate(m, -1.6, True, height=2.3)
    for side in (-1, 1):
        mill(m, side * 2.75)
        m.lathe([(0.8, 2.6), (0.8, 3.3), (1.85, 5.2), (1.85, 5.8), (1.5, 5.8), (0.5, 4.4), (0, 4.4)], (side * 1.92, 0.9, 0),
                ["HULL_DARK", "HULL", "PAINT", "HULL", "ASH_DARK", "ASH_DARK"], sides=8)
        m.ribs([(0.83, 3.25), (1.88, 5.15), (1.9, 5.75)], (side * 1.92, 0.9, 0), 8, 0.12)
    return m


def workshop_powder_sparing() -> Model:
    """Second upgrade, for less sulphur: a round lid closes the funnel, and two fat pipes take the dust back to the mills."""
    m = workshop_powder()
    m.name = "workshop_powder_sparing"
    m.lathe([(2.5, 5.9), (2.2, 6.6), (1.2, 7.1), (0.45, 7.2), (0.45, 7.6), (0, 7.6)], (0, 0.6, 0),
            ["HULL", "HULL", "HULL_DARK", "PAINT", "PAINT"], sides=8)
    m.ribs([(2.52, 5.95), (2.23, 6.62), (1.22, 7.12)], (0, 0.6, 0), 8, 0.12)
    for side in (-1, 1):
        mill(m, side * 2.75)
        m.tube([(side * 1.2, -0.2, 6.9), (side * 2.75, -1.9, 6.6), (side * 2.75, -2.55, 4.5)], 0.42, "PAINT")
    return m


def workshop_powder_broken() -> Model:
    """It blew up: the walls stand round a black hole, and the funnel lies on its side."""
    m = Model("workshop_powder_broken", "buildings", 2500)
    powder_yard(m)
    m.leaning((4.5, 4.3, 2.4), (0, 0.35, 0.3), ribs=(0, 3))
    gate(m, -1.6, False, height=2.3)
    m.break_off((0, 0, 1.3), (0.25, -0.3, 1))
    m.drum(0.8, 2.3, (1.3, -0.9, 2.0), "HULL", upper=2.1, sides=8, axis="y", turn=40)
    m.drum(1.8, 0.1, (2.04, -1.78, 2.0), "ASH_DARK", sides=8, axis="y", turn=40)
    m.rubble([(-1.6, 1.4, 1.6), (-2.5, -2.5, 1.5), (0.2, 2.7, 1.2)], "HULL_DARK", z=0.6)
    return m


def workshop_cable(lit: bool = True) -> Model:
    """Draws copper into cable. Its shape is a giant reel lying across the roof, like a letter H from above."""
    m = Model("workshop_cable", "buildings", 2500)
    m.base(WIDE, WIDE)
    m.leaning((6.6, 4.9, 2.4), (0, 1.0, 0.3), lean=0.9, ribs=(0, 3))
    gate(m, -1.2, lit, height=2.3)
    for x in (-2.75, 2.75):
        m.drum(2.6, 0.5, (x, 1.0, 4.6), "HULL", sides=12, axis="x", bevel=0.09)
        m.drum(0.75, 0.8, (x, 1.0, 4.6), "PAINT", sides=8, axis="x", bevel=0.08)
        for way in range(6):
            a = math.radians(way * 60 + 15)
            m.tube([(x, 1.0 + 0.7 * math.cos(a), 4.6 + 0.7 * math.sin(a)), (x, 1.0 + 2.35 * math.cos(a), 4.6 + 2.35 * math.sin(a))], 0.36, "HULL_DARK", sides=4)
        # A cradle holds the reel.
        m.slab([(-1.2, 2.5), (3.2, 2.5), (2.2, 3.6), (-0.2, 3.6)], 0.8, (x, 0, 0), "HULL_DARK", bevel=0.1)
    m.drum(1.65, 5.0, (0, 1.0, 4.6), "OLD_RUST", sides=12, axis="x")
    # Dark straps hold the wound cable.
    for x in (-1.3, 1.3):
        m.drum(1.74, 0.35, (x, 1.0, 4.6), "HULL_DARK", sides=12, axis="x")
    return m


def workshop_cable_broken() -> Model:
    """The reel has come apart: one end lies flat, and the core has crashed through the roof."""
    m = workshop_cable(lit=False)
    m.name = "workshop_cable_broken"
    m.break_off((0, 0, 2.3), (-0.3, 0.25, 1))
    m.drum(1.4, 4.0, (0.3, 1.2, 2.3), "OLD_RUST", sides=10, axis="x", turn=48)
    m.drum(2.2, 0.4, (-1.55, -1.6, 2.7), "HULL", sides=14)
    m.drum(0.6, 0.1, (-1.55, -1.6, 3.1), "ASH_DARK", sides=8)
    m.rubble([(2.7, -2.5, 1.5), (2.8, 2.4, 1.3)], "HULL_DARK", z=0.3)
    return m


def workshop_glass(lit: bool = True) -> Model:
    """Melts sand to glass. Its shape is a round beehive kiln with a short, fat flue."""
    m = Model("workshop_glass", "buildings", 2500)
    m.round_base(WIDE / 2)
    gate(m, -1.5, lit, height=2.0)
    m.lathe([(0, 0.32), (3.3, 0.32), (3.3, 1.5), (3.45, 1.5), (3.45, 1.95), (3.2, 1.95), (2.75, 3.2), (1.95, 4.2), (1.1, 4.75),
             (1.0, 5.8), (1.25, 5.8), (1.25, 6.3), (0.8, 6.3), (0.8, 5.6), (0, 5.6)], (0, 0.3, 0),
            ["HULL", "HULL", "HULL_DARK", "HULL_DARK", "HULL_DARK", "HULL", "HULL", "HULL", "HULL_DARK", "PAINT", "PAINT", "HULL", "ASH_DARK", "ASH_DARK"],
            sides=10)
    m.ribs([(3.4, 0.32), (3.35, 1.9), (2.85, 3.2), (2.05, 4.22), (1.15, 4.8)], (0, 0.3, 0), 10, 0.2)
    return m


def workshop_glass_broken() -> Model:
    """The dome has cracked open like an egg, and the flue lies in front of it."""
    m = workshop_glass(lit=False)
    m.name = "workshop_glass_broken"
    # Join the bands of the dome into one closed shape, so that the cut across it gets filled.
    bmesh.ops.remove_doubles(m.whole, verts=m.whole.verts[:], dist=1e-4)
    m.break_off((0, 0.2, 2.7), (0.65, -0.3, 1))
    m.drum(1.0, 2.2, (2.1, -2.0, 1.25), "PAINT", sides=10, axis="x", turn=35)
    m.rubble([(2.7, 0.9, 1.5), (-2.3, -2.3, 1.2)], "HULL", z=0.4)
    return m


def pump_house(m: Model, lit: bool) -> None:
    m.base(WIDE, 6.0, cut=1.2)
    m.leaning((3.9, 2.5, 1.9), (-0.6, 1.5, 0.3), ribs=(0, 2))
    m.box((2.4, 0.9, 0.95), (-0.7, -2.4, 0.3), "HULL", narrow=(0.85, 0.8), bevel=0.1)
    m.box((1.5, 0.2, 0.4), (-0.7, -2.8, 0.6), "LAMP" if lit else "ASH_DARK")


def pump(lit: bool = True) -> Model:
    """Lifts meltwater or molten slag. Its shape is a big spoked wheel that faces the front, and a fat pipe bent into the ground."""
    m = Model("pump", "buildings", 2500)
    pump_house(m, lit)
    x, y, z = -0.7, -1.0, 4.0
    hoop(m, 3.1, 2.4, 0.6, (x, y, z), "HULL", parts=12)
    # A dark plate behind the spokes makes the wheel stand out from far away.
    m.drum(2.5, 0.2, (x, y + 0.18, z), "ASH_DARK", sides=12, axis="y")
    for way in (15, 105):
        a = math.radians(way)
        m.tube([(x - 2.6 * math.cos(a), y, z - 2.6 * math.sin(a)), (x + 2.6 * math.cos(a), y, z + 2.6 * math.sin(a))], 0.27, "HULL")
    m.drum(0.7, 1.0, (x, y, z), "PAINT", sides=8, axis="y")
    m.drum(0.3, 2.4, (x, y + 1.2, z), "HULL_DARK", sides=6, axis="y")
    m.box((1.0, 0.8, 2.5), (x, 1.2, 1.9), "HULL_DARK")
    m.tube([(0.6, 1.5, 1.4), (2.9, 1.5, 1.4), (2.9, -1.5, 1.4), (2.9, -1.5, -1.0)], 0.65, "HULL", sides=8)
    m.drum(0.88, 0.4, (2.9, -1.5, 0.3), "PAINT", sides=8)
    return m


def pump_broken() -> Model:
    """The wheel has come off and lies in pieces, and the pipe is torn open."""
    m = Model("pump_broken", "buildings", 2500)
    pump_house(m, False)
    m.tube([(0.6, 1.5, 1.4), (2.9, 1.5, 1.4), (2.9, -1.5, 1.4), (2.9, -1.5, -1.0)], 0.65, "HULL", sides=8)
    m.break_off((0, 0, 1.6), (0.25, -0.15, 1))
    m.tube([(2.9, 0.2, 1.2), (3.0, -2.2, 1.0)], 0.6, "HULL", sides=8, caps=True)
    hoop(m, 2.9, 2.2, 0.5, (-0.6, -0.4, 1.9), "HULL", along="z", parts=12, keep=range(4, 11))
    m.rubble([(1.5, -1.9, 1.3), (-0.6, 1.4, 1.5)], "HULL_DARK", z=0.4)
    return m


def generator(lit: bool = True) -> Model:
    """Powers one more shield. Fills one tile. Signature: a fat drum that lies across a small square, wound with three thick coils."""
    m = Model("generator", "buildings", 2500)
    m.base(3.7, 3.7, cut=0.6)
    middle = 1.6
    # The cradle that holds the drum at both ends.
    for side in (-1, 1):
        m.slab([(-1.45, 0.3), (-1.0, 1.5), (-0.55, 2.05), (0.55, 2.05), (1.0, 1.5), (1.45, 0.3)], 0.42, (side * 1.42, 0.1, 0), "HULL")
        m.drum(0.5, 0.3, (side * 1.72, 0.1, middle), "HULL_DARK", axis="x", sides=8, bevel=0.05)
        m.drum(0.22, 0.44, (side * 1.72, 0.1, middle), "PAINT", axis="x", sides=6)
    m.drum(0.88, 2.6, (0, 0.1, middle), "HULL_DARK", axis="x", sides=12)
    for x in (-0.8, 0, 0.8):
        m.drum(1.14, 0.42, (x, 0.1, middle), "PAINT", axis="x", sides=12, bevel=0.07)
    # A lit window between the coils, on the front.
    for x in (-0.4, 0.4):
        m.slab([(-1.02, 1.35), (-0.92, 1.95), (-0.7, 1.95), (-0.7, 1.35)], 0.26, (x, 0, 0), "LAMP" if lit else "ASH_DARK", bevel=0)
    # The switch box in front, with cables up to the drum and out to both sides.
    m.box((1.5, 0.6, 0.85), (0, -1.45, 0.3), "HULL", top="HULL_DARK", bevel=0.08)
    m.box((0.9, 0.08, 0.3), (0, -1.77, 0.62), "ASH_DARK", bevel=0)
    for side in (-1, 1):
        m.tube([(side * 0.55, -1.4, 0.9), (side * 1.2, -1.35, 0.9), (side * 1.42, -1.0, 0.75), (side * 1.42, -0.8, 1.3)], 0.12, "HULL_DARK", sides=6)
    # Cooling fins at the back.
    for x in (-1.05, -0.63, -0.21, 0.21, 0.63, 1.05):
        m.slab([(1.0, 0.3), (1.7, 0.3), (1.7, 1.0), (1.25, 1.35), (1.0, 1.35)], 0.16, (x, 0, 0), "HULL", bevel=0)
    return m


def generator_broken() -> Model:
    """The drum has burst: one end is gone, and a coil lies beside it."""
    m = generator(False)
    m.name = "generator_broken"
    m.break_off((0.35, 0, 1.55), (0.8, -0.25, 1))
    hoop(m, 1.12, 0.84, 0.4, (0.7, -0.75, 0.9), "PAINT", along="z", parts=12, keep=range(1, 10))
    m.rubble([(1.4, 1.1, 0.7), (-1.3, -1.4, 0.5)], "HULL_DARK", z=0.3)
    return m


def workshop_plate(lit: bool = True) -> Model:
    """Presses repair plates for shields. Its shape is a great press: a square block on four pillars, with one thick piston on top."""
    m = Model("workshop_plate", "buildings", 2500)
    m.base(WIDE, WIDE)
    m.box((5.2, 4.6, 1.5), (0, 0.9, 0.3), "HULL_DARK", narrow=(0.92, 0.92), bevel=0.14)
    gate(m, -1.3, lit, height=1.9)
    # The plate that is being pressed lies between the table and the block, and its edge glows.
    m.box((3.3, 3.0, 0.3), (0, 0.9, 1.8), "HULL", bevel=0.05)
    m.box((2.5, 2.3, 0.14), (0, 0.9, 2.1), "LAMP" if lit else "ASH_DARK")
    for x in (-2.35, 2.35):
        for y in (-1.15, 2.95):
            m.box((1.0, 1.0, 4.6), (x, y, 0.3), "HULL", narrow=(0.85, 0.85), bevel=0.1)
            m.drum(0.42, 0.35, (x, y, 5.2), "HULL_DARK", sides=6)
    m.box((5.9, 5.3, 1.1), (0, 0.9, 4.1), "HULL", narrow=(0.94, 0.94), bevel=0.16)
    m.box((3.0, 2.7, 1.3), (0, 0.9, 2.85), "HULL_DARK", bevel=0.1)
    for x in (-1.9, 1.9):
        m.box((0.7, 4.7, 0.16), (x, 0.9, 5.17), "PAINT", bevel=0.04)
    m.drum(1.25, 1.0, (0, 0.9, 5.15), "HULL_DARK", sides=10, bevel=0.1)
    m.drum(0.85, 0.9, (0, 0.9, 6.1), "HULL", sides=10, bevel=0.1)
    # Finished plates lean in a rack beside the gate.
    for step in range(4):
        m.slab([(-3.3 + step * 0.42, 0.3), (-3.12 + step * 0.42, 0.3), (-2.82 + step * 0.42, 1.75), (-3.0 + step * 0.42, 1.75)], 1.1, (2.95, 0, 0), "PAINT" if step == 0 else "HULL",
               bevel=0.03)
    return m


def workshop_plate_broken() -> Model:
    """The block has fallen off two of its pillars and lies aslant over the table."""
    m = workshop_plate(lit=False)
    m.name = "workshop_plate_broken"
    m.break_off((0, 0.9, 2.2), (0.45, -0.1, 1))
    m.slab([(-2.9, 0.55), (-2.55, -0.3), (2.6, 2.3), (2.25, 3.2)], 4.4, (0.7, 0.9, 0.3), "HULL", along="y", bevel=0.14)
    m.drum(0.85, 1.9, (-2.5, -2.3, 1.1), "HULL_DARK", sides=8, axis="x", turn=30)
    m.rubble([(2.8, -2.6, 1.3), (-3.0, 2.9, 1.2)], "HULL", z=0.3)
    return m


def storehouse(lit: bool = True) -> Model:
    """Keeps powder near the guns. Its shape is four fat, round tubs in a square, sunk in one low block with thick, sloping walls."""
    m = Model("storehouse", "buildings", 2500)
    m.base(WIDE, WIDE)
    m.box((7.0, 5.5, 1.9), (0, 0.75, 0.3), "HULL", narrow=(0.86, 0.84), bevel=0.2)
    for side in (-1, 1):
        for y in (-0.9, 0.75, 2.4):
            m.buttress((side * 3.4, y, 0.3), side * 90, 1.9, deep=0.25, lean=0.42, wide=0.45)
    gate(m, -1.6, lit, height=1.7)
    for x in (-1.45, 1.45):
        for y in (-0.55, 2.05):
            # Each tub has a painted band and a flat lid that a blast can lift, with a dark handle.
            m.lathe([(1.2, 1.9), (1.2, 2.55), (1.28, 2.6), (1.28, 3.0), (1.1, 3.15), (0, 3.25)], (x, y, 0),
                    ["HULL_DARK", "HULL_DARK", "PAINT", "HULL", "HULL"], sides=10)
            m.box((1.2, 0.24, 0.2), (x, y, 3.2), "HULL_DARK", turn=45 if x * (y - 0.75) > 0 else -45)
    m.box((0.5, 5.0, 0.35), (0, 0.75, 2.15), "HULL_DARK", bevel=0.05)
    return m


def storehouse_broken() -> Model:
    """It burned out or blew up: a black hole where the tubs stood, and one lid far off in a corner."""
    m = storehouse(lit=False)
    m.name = "storehouse_broken"
    m.break_off((0, 0.75, 1.5), (0.3, -0.15, 1))
    m.drum(2.2, 0.08, (0.1, 0.6, 1.75), "ASH_DARK", sides=9)
    m.slab([(-1.25, 0), (1.25, 0), (1.25, 0.3), (-1.25, 0.3)], 2.3, (-2.3, -2.5, 0.35), "PAINT", turn=25, bevel=0.08)
    hoop(m, 1.2, 0.95, 0.9, (1.6, 1.9, 1.5), "HULL_DARK", along="z", parts=10, keep=range(0, 6))
    m.rubble([(2.9, -2.4, 1.3), (0.6, -0.3, 1.1)], "HULL", z=0.6)
    return m


def battery(lit: bool = True) -> Model:
    """Keeps power for a fight. Fills one tile. Its shape is three long, upright cells side by side, like the teeth of a comb."""
    m = Model("battery", "buildings", 1500)
    m.base(3.7, 3.7, cut=0.5)
    m.box((3.2, 2.9, 0.35), (0, 0.1, 0.3), "HULL_DARK", bevel=0.06)
    for x in (-1.08, 0, 1.08):
        m.box((0.78, 2.7, 1.7), (x, 0.1, 0.5), "HULL", narrow=(0.88, 0.95), bevel=0.09)
        m.box((0.44, 2.2, 0.14), (x, 0.1, 2.19), "PAINT", bevel=0.03)
        for y in (-0.85, 1.05):
            m.drum(0.17, 0.24, (x, y, 2.3), "HULL_DARK", sides=6)
        # A lit window in the front of each cell, as tall as the cell.
        m.slab([(-1.32, 0.75), (-1.2, 0.75), (-1.14, 1.95), (-1.27, 1.95)], 0.3, (x, 0, 0), "LAMP" if lit else "ASH_DARK", bevel=0)
    m.tube([(-1.08, 1.05, 2.5), (0, 1.05, 2.5), (1.08, 1.05, 2.5)], 0.09, "HULL_DARK", sides=5)
    return m


def battery_broken() -> Model:
    """One cell has burst, one leans against the last."""
    m = battery(lit=False)
    m.name = "battery_broken"
    m.break_off((0.1, 0, 1.0), (0.8, -0.2, 1))
    m.box((0.78, 2.5, 1.5), (1.2, 0.2, 0.75), "HULL", shift=(0.65, 0.1), bevel=0.09)
    m.rubble([(0.2, -1.4, 0.8), (-1.2, -1.45, 0.5)], "HULL_DARK", z=0.3)
    m.rubble([(0.6, 1.4, 0.6)], "PAINT", z=0.5)
    return m


def mess_hall(lit: bool = True) -> Model:
    """Where crews eat. The warmest building: eight sides, a ring of lit windows, and one fat chimney in the middle of the roof.

    The game can let steam out of the chimney, 5.9 m above the ground.
    """
    m = Model("mess_hall", "buildings", 2500)
    light = "LAMP" if lit else "ASH_DARK"
    m.base(WIDE, WIDE)
    m.lathe([(3.6, 0.3), (3.45, 1.1), (3.25, 1.1), (3.15, 2.1), (3.55, 2.1), (3.55, 2.4), (2.0, 3.5), (1.9, 4.0), (1.5, 4.2), (0, 4.2)], (0, 0, 0),
            ["HULL", "HULL", "HULL_DARK", "HULL_DARK", "HULL", "HULL", light, "HULL_DARK", "HULL_DARK"], sides=8)
    for way in range(8):
        # A window in each side, and a rib on each corner that runs on over the roof.
        a = math.radians(way * 45)
        if way:
            m.box((1.9, 0.16, 0.72), (2.98 * math.sin(a), -2.98 * math.cos(a), 1.24), light, turn=way * 45, bevel=0)
        b = math.radians(way * 45 + 22.5)
        x, y = math.sin(b), -math.cos(b)
        m.tube([(3.6 * x, 3.6 * y, 0.3), (3.6 * x, 3.6 * y, 2.45), (2.0 * x, 2.0 * y, 3.6)], 0.2, "PAINT" if way % 2 else "HULL_DARK", sides=4, caps=True)
    # The door, with a canopy and a wide, warm opening.
    for side in (-1, 1):
        m.box((0.4, 0.9, 1.9), (side * 1.15, -3.25, 0.3), "HULL", bevel=0.06)
    m.box((3.0, 1.2, 0.3), (0, -3.15, 2.2), "PAINT", bevel=0.07)
    m.box((1.9, 0.3, 1.75), (0, -3.15, 0.35), light, bevel=0)
    m.lathe([(0.95, 4.1), (0.8, 5.2), (1.0, 5.3), (1.0, 5.8), (0.72, 5.8), (0.72, 5.1), (0, 5.1)], (0, 0, 0),
            ["HULL_DARK", "HULL_DARK", "PAINT", "HULL", "ASH_DARK", "ASH_DARK"], sides=8)
    return m


def mess_hall_broken() -> Model:
    """One side and the chimney have fallen in."""
    m = mess_hall(lit=False)
    m.name = "mess_hall_broken"
    m.break_off((0.4, 0, 2.0), (0.75, -0.3, 1))
    m.lathe([(0.95, 0), (0.8, 1.1), (1.0, 1.2), (1.0, 1.7), (0.72, 1.7), (0.72, 0.9), (0, 0.9)], (2.3, -1.3, 0.3),
            ["HULL_DARK", "HULL_DARK", "PAINT", "HULL", "ASH_DARK", "ASH_DARK"], sides=8)
    m.box((3.0, 1.9, 0.25), (1.2, 1.6, 0.9), "HULL", shift=(0.3, 0.2), turn=25, bevel=0.05)
    m.rubble([(0.3, -1.2, 1.0), (2.6, 0.9, 0.8), (-0.4, 1.0, 0.7)], "HULL_DARK", z=0.3)
    return m


MODELS = [assembly_shop, assembly_shop_broken, drill, drill_broken, drill_faster, drill_fastest, drill_armoured,
          deep_drill, deep_drill_broken, metal_drill, metal_drill_broken, workshop_powder, workshop_powder_broken, workshop_powder_faster, workshop_powder_double,
          workshop_powder_sparing, workshop_cable, workshop_cable_broken, workshop_glass, workshop_glass_broken, pump, pump_broken,
          generator, generator_broken, workshop_plate, workshop_plate_broken, storehouse, storehouse_broken, battery, battery_broken, mess_hall, mess_hall_broken]
