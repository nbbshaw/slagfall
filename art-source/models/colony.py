"""The main building of each kind of colony, and the homes round it."""

import math

import bmesh
from buildings import hoop, spot
from kit import FOOTING, Model, Point

FOLDER = "colony"
# The palette has no green. If the art lead adds one for plants, change this line and build again.
PLANTED = "DUST"


def cut(m: Model, at: Point, way: Point) -> None:
    """Breaks off a side. Joining the bands of round parts first makes them closed, so that the cut gets filled."""
    bmesh.ops.remove_doubles(m.whole, verts=m.whole.verts[:], dist=1e-4)
    m.break_off(at, way)


def lamp(lit: bool) -> str:
    return "LAMP" if lit else "ASH_DARK"


def mine_pit(m: Model) -> None:
    """A stepped bowl. Its rim stands above the ground, because the land under a building is not cut open."""
    m.lathe([(5.9, -FOOTING), (5.6, 1.7), (4.7, 1.7), (4.5, 1.15), (3.7, 1.15), (3.5, 0.6), (2.6, 0.6), (2.4, 0.12), (0, 0.12)],
            (0, 0, 0),
            ["HULL_DARK", "HULL", "HULL_DARK", "HULL_DARK", "ASH_DARK", "HULL_DARK", "ASH_DARK", "ASH_DARK"], sides=10)
    m.ribs([(6.0, -0.5), (5.72, 1.72), (4.75, 1.82)], (0, 0, 0), 10, 0.3)


def colony_mine(lit: bool = True) -> Model:
    """Digs metal. Its shape is a wide, stepped pit with a lopsided headframe on its back rim that holds up a winding wheel."""
    m = Model("colony_mine", FOLDER, 6000)
    winding_house(m, lit)
    for y in (3.4, 5.0):
        m.tube([(-4.0, y, 2.4), (1.0, y, 6.2)], 0.36, "HULL", caps=True)
        m.tube([(1.9, y, 0.4), (1.0, y, 6.2)], 0.36, "HULL")
    m.box((1.2, 2.6, 0.8), (1.0, 4.2, 5.8), "HULL_DARK")
    winding_wheel(m, (1.1, 2.8, 6.1), "y")
    m.tube([(-0.7, 2.8, 6.1), (-0.7, 0.2, 0.1)], 0.14, "HULL", sides=4)
    m.box((1.3, 1.3, 1.1), (-0.7, 0.2, 0.7), "RUST", narrow=(1.15, 1.15), bevel=0.14)
    mine_pit(m)
    return m


def winding_house(m: Model, lit: bool) -> None:
    m.leaning((3.4, 4.3, 2.5), (-4.2, 3.0, 0.6), lean=0.88, ribs=(0, 3))
    m.armour(3.5, (0.75, 3.05), (5.2, 5.0), (-4.2, 0), ribs=3, panel=(0.32, 0.45, 0.95, 1.7))
    m.slab([(1.35, 3.0), (4.9, 3.0), (4.9, 4.75)], 2.9, (-4.2, 0, 0), "HULL_DARK")
    m.box((1.7, 0.3, 0.6), (-4.2, 0.98, 2.1), lamp(lit))


def winding_wheel(m: Model, at: Point, along: str, keep: range | None = None) -> None:
    """A wheel with three bars across it, on a dark plate that makes it stand out from far away."""
    hoop(m, 1.85, 1.3, 0.55, at, "HULL", along=along, parts=12, keep=keep)
    x, y, z = at
    if along == "y":
        m.drum(1.4, 0.2, (x, y + 0.12, z), "ASH_DARK", axis="y")
    m.drum(0.5, 0.8, (x, y, z - (0.4 if along == "z" else 0)), "RUST", sides=8, axis=along)
    for way in (0, 60, 120):
        a, b, _ = spot(way, 1.4, 0)
        ends = [(x + s * a, y, z + s * b) if along == "y" else (x + s * a, y + s * b, z) for s in (-1, 1)]
        m.tube(ends, 0.16, "HULL", sides=4)


def colony_mine_broken() -> Model:
    """The headframe has fallen into the pit with its wheel, and one side of the rim has slid down."""
    m = Model("colony_mine_broken", FOLDER, 6000)
    winding_house(m, False)
    cut(m, (-4.2, 3.0, 2.6), (0.4, -0.3, 1))
    mine_pit(m)
    m.tube([(1.9, 5.0, 0.4), (1.7, 5.0, 3.4)], 0.36, "HULL", caps=True)
    m.tube([(-3.6, 1.4, 2.3), (3.4, 3.6, 2.0)], 0.36, "HULL", caps=True)
    winding_wheel(m, (-0.7, -1.0, 1.7), "z", keep=range(2, 12))
    m.tube([(-0.7, -1.0, 0.1), (-0.7, -1.0, 1.4)], 0.8, "HULL_DARK")
    m.rubble([(4.4, -1.7, 2.7), (3.0, -2.7, 2.0), (2.7, -0.4, 1.9), (4.6, 0.8, 1.9)], "HULL_DARK", z=0.6)
    return m


# Where each greenhouse stands, and how far forward it reaches.
FORK = ((-4.1, -5.8), (0, -3.0), (4.1, -5.8))


def vault(m: Model, x: float, front: float, cover: float, lit: bool) -> None:
    """One greenhouse, back to the barn: a half-round roof with ribs over a planted bed, and a door in its round end.

    The roof starts at `cover`. In front of that, a broken greenhouse has only its ribs and its bed.
    """
    radius, back = 1.55, 3.2
    m.box((radius * 2 + 0.3, back - front, 0.7 + FOOTING), (x, (front + back) / 2, -FOOTING), "HULL")

    def arch(size: float) -> list[tuple[float, float]]:
        return [(size * math.cos(math.pi * s / 6), 0.7 + 1.25 * size * math.sin(math.pi * s / 6)) for s in (0, 1.1, 2.3, 3.7, 4.9, 6)]

    if cover < back:
        m.slab(arch(radius), back - cover, (x, (cover + back) / 2, 0), PLANTED, along="y")
    for step in range(4):
        y = front + 0.2 + step * (back - front - 0.4) / 3
        if y > cover:
            m.slab(arch(radius + 0.14), 0.36, (x, y, 0), "HULL", along="y")
        else:
            m.slab(arch(radius + 0.14) + arch(radius - 0.22)[::-1], 0.36, (x, y, 0), "HULL", along="y")
    if cover > front:
        planted_bed(m, x, front + 0.3, cover - 0.3, 0.7)
    else:
        m.box((1.3, 0.12, 1.5), (x, front - 0.06, 0.72), lamp(lit))


def planted_bed(m: Model, x: float, front: float, back: float, z: float) -> None:
    """Soil with two rows of round fungus caps."""
    m.box((2.6, back - front, 0.15), (x, (front + back) / 2, z), "DUST")
    count = max(1, round((back - front) / 1.7))
    for step in range(count):
        y = front + (step + 0.5) * (back - front) / count
        for side in (-0.65, 0.65):
            m.drum(0.55, 0.5, (x + side, y, z + 0.13), "HULL", upper=0.2, sides=5)


def colony_farm(lit: bool = True) -> Model:
    """Grows food under cover. Its shape is a fork: three long, round-roofed greenhouses that reach forward from a barn."""
    m = Model("colony_farm", FOLDER, 6000)
    barn(m)
    for x, front in FORK:
        vault(m, x, front, front - 0.1, lit and x == 0)
    m.box((3.0, 2.6, 0.4 + FOOTING), (0, -4.4, -FOOTING), "HULL_DARK")
    planted_bed(m, 0, -5.5, -3.3, 0.4)
    return m


def barn(m: Model) -> None:
    m.box((11.8, 2.9, 0.4 + FOOTING), (0, 4.3, -FOOTING), "HULL_DARK")
    m.leaning((11.6, 2.8, 2.6), (0, 4.3, 0.4), lean=0.93, ribs=(0, 2))
    for x in (-3.6, 3.6):
        m.armour(4.3, (2.7, 2.85), (5.6, 4.15), (x, 0), ribs=3, panel=(0.32, 0.5, 0.95, 1.2) if x > 0 else None)
        m.slab([(3.1, 2.8), (5.4, 2.8), (5.4, 4.0)], 3.8, (x, 0, 0), "HULL_DARK")
    m.lathe([(1.35, 0.4), (1.35, 4.3), (1.5, 4.3), (1.5, 4.8), (0, 5.4)], (0, 4.2, 0),
            ["HULL", "HULL_DARK", "HULL_DARK", "HULL_DARK"], sides=8)
    m.ribs([(1.4, 0.4), (1.4, 4.3)], (0, 4.2, 0), 8, 0.14)


def colony_farm_broken() -> Model:
    """The covers are torn off: bare ribs stand over the beds, and the barn has lost its roof and tank."""
    m = Model("colony_farm_broken", FOLDER, 6000)
    barn(m)
    cut(m, (0, 4.3, 2.4), (0.12, -0.25, 1))
    for (x, front), cover in zip(FORK, (-1.2, 3.2, 1.2), strict=True):
        vault(m, x, front, cover, False)
    m.drum(1.3, 2.4, (0.2, -4.4, 1.2), "HULL", sides=10, axis="x", turn=25)
    m.drum(1.42, 0.5, (0.9, -4.07, 1.2), "RUST", sides=10, axis="x", turn=25)
    return m


def furnace(m: Model) -> None:
    """The furnace stack: a wide foot, a fat belly and a narrower throat."""
    m.lathe([(3.1, 0.3), (3.1, 1.5), (2.5, 1.9), (2.9, 3.6), (3.05, 3.6), (3.05, 4.2), (2.85, 4.2), (1.75, 7.0),
             (2.05, 7.0), (2.05, 7.7), (1.45, 7.7), (1.3, 6.8), (0, 6.8)], (-1.7, 2.3, 0),
            ["HULL_DARK", "HULL_DARK", "HULL", "RUST", "RUST", "RUST", "HULL",
             "RUST", "RUST", "HULL", "ASH_DARK", "ASH_DARK"], sides=10)
    m.ribs([(3.2, 0.3), (3.15, 1.5), (2.6, 1.95), (3.0, 3.6), (3.1, 4.2), (2.9, 4.25), (1.85, 6.95)], (-1.7, 2.3, 0), 10, 0.2)


def colony_foundry(lit: bool = True) -> Model:
    """Melts metal. Its shape is one fat furnace with a long ramp up to its mouth, beside a casting hall with a raised ridge."""
    m = Model("colony_foundry", FOLDER, 6000)
    m.base(11.8, 11.8, cut=1.4)
    furnace(m)
    ramp(m, 1.0)
    casting_hall(m, lit)
    return m


def ramp(m: Model, much: float) -> None:
    """The slope that carries metal up from the front corner to the furnace's mouth. `much` is how much of it still stands."""
    foot, mouth = (-4.7, -4.9), (-2.1, 1.1)
    x, y = mouth[0] - foot[0], mouth[1] - foot[1]
    long, turn = math.hypot(x, y) * much, math.degrees(math.atan2(y, x)) - 90
    rise = 6.4 * much
    for aside, wide, up, colour in ((0, 1.1, 0.0, "ASH_DARK"), (-0.75, 0.4, 0.35, "HULL"), (0.75, 0.4, 0.35, "HULL")):
        way = math.radians(turn)
        at = (foot[0] + aside * math.cos(way), foot[1] + aside * math.sin(way), 0)
        m.slab([(0, 0.2), (1.6 * much, 0.2), (long, rise - 0.2), (long, rise + 0.7 + up), (0, 0.7 + up)], wide, at, colour, turn=turn)


def casting_hall(m: Model, lit: bool, *, torn: bool = False) -> None:
    """The long hall beside the furnace. When `torn`, half of its raised ridge is gone and leaves a hole."""
    m.slab([(-1.9, 0.3), (1.9, 0.3), (1.9, 2.7), (0.9, 3.4), (-0.9, 3.4), (-1.9, 2.7)], 10.0,
           (3.6, 0, 0), "HULL", top="HULL_DARK", along="y", bevel=0.12)
    for y in (-4.4, -2.2, 0, 2.2, 4.4):
        for side in (-1, 1):
            m.slab([(side * 2.2, 0.3), (side * 1.8, 0.3), (side * 1.8, 2.6), (side * 0.9, 3.35), (side * 0.9, 3.65), (side * 2.0, 2.85)], 0.4, (3.6, y, 0), "HULL_DARK", along="y")
    ridge = [(-0.9, 3.2), (0.9, 3.2), (0.9, 4.3), (0, 4.8), (-0.9, 4.3)]
    m.slab(ridge, 3.6 if torn else 8.0, (3.6, 2.2 if torn else 0, 0), "HULL", along="y")
    if torn:
        m.box((2.4, 3.8, 0.5), (3.6, -1.7, 3.0), "ASH_DARK", turn=8)
    m.box((2.6, 0.2, 1.9), (3.6, -5.05, 0.33), "ASH_DARK")
    m.box((2.6, 0.24, 0.35), (3.6, -5.08, 2.25), lamp(lit))
    # The runner that brings metal from the furnace.
    m.box((1.6, 1.6, 1.2), (1.3, 1.6, 0.3), "HULL_DARK")


def colony_foundry_broken() -> Model:
    """The furnace has burst: its throat lies in the yard, half the ramp is down and the hall's ridge is torn off."""
    m = Model("colony_foundry_broken", FOLDER, 6000)
    m.base(11.8, 11.8, cut=1.4)
    furnace(m)
    cut(m, (-1.7, 2.3, 4.6), (0.4, -0.15, 1))
    casting_hall(m, False, torn=True)
    ramp(m, 0.45)
    m.drum(1.8, 2.2, (-0.6, -3.0, 1.9), "HULL", upper=1.3, sides=12, axis="x", turn=-25)
    m.drum(1.6, 0.5, (0.65, -3.58, 1.9), "RUST", sides=12, axis="x", turn=-25)
    m.drum(1.1, 0.06, (0.92, -3.7, 1.9), "ASH_DARK", sides=12, axis="x", turn=-25)
    m.rubble([(-4.6, -0.2, 1.7), (-2.4, -1.4, 1.4), (4.6, -5.0, 1.3)], "HULL_DARK", z=0.3)
    return m


def colony_university(lit: bool = True) -> Model:
    """Research. Its shape is a wide dome with a dark slit and a telescope, on the middle of a long, low hall."""
    m = Model("colony_university", FOLDER, 6000)
    m.base(11.8, 6.4, cut=1.0)
    m.round_base(4.9, height=0.33)
    for side in (-1, 1):
        m.leaning((4.0, 5.0, 2.4), (side * 3.9, 0, 0.3), lean=0.86, ribs=(0, 3))
    radius = 3.9
    m.lathe([(4.2, 0.3), (4.2, 2.3), (4.35, 2.3), (4.35, 2.8), (radius, 2.8)], (0, 0, 0), ["HULL_DARK", "HULL_DARK", "RUST", "HULL_DARK"],
            sides=10)
    m.dome(radius, (0, 0, 2.8), "HULL", sides=10, rings=3, height=4.0)
    m.ribs([(radius * math.cos(a) + 0.03, 2.8 + 4.0 * math.sin(a)) for a in (0, math.pi / 6, math.pi / 3, 1.45)], (0, 0, 0), 10, 0.16)
    # The slit runs from the front up over the top.
    for wide, high, colour, x in ((1.7, 0.1, "ASH_DARK", 0),
                                  (0.24, 0.3, "HULL", -0.95), (0.24, 0.3, "HULL", 0.95)):
        ways = [math.radians(10 + step * 15) for step in range(8)]
        outer = [(-(radius + high) * math.cos(a), 2.8 + (4.0 + high) * math.sin(a)) for a in ways]
        inner = [(-(radius - 0.5) * math.cos(a), 2.8 + 3.5 * math.sin(a)) for a in reversed(ways)]
        m.slab(outer + inner, wide, (x, 0, 0), colour)
    m.tube([(0, -1.0, 4.5), (0, -4.2, 7.0)], 0.55, "RUST", sides=8, caps=True)
    m.tube([(0, -4.15, 6.96), (0, -4.6, 7.31)], 0.72, "HULL_DARK", sides=8, caps=True)
    m.box((2.9, 1.3, 2.9), (0, -4.2, 0.3), "HULL", narrow=(0.86, 0.86), bevel=0.14)
    m.box((1.9, 0.3, 2.3), (0, -4.72, 0.33), "HULL_DARK", bevel=0.05)
    m.box((1.5, 0.12, 2.1), (0, -4.85, 0.34), lamp(lit))
    return m


def colony_university_broken() -> Model:
    """The dome is cracked open like an egg, and the telescope has fallen out in front of it."""
    m = colony_university(lit=False)
    m.name = "colony_university_broken"
    cut(m, (0.6, 0, 5.4), (0.75, -0.12, 1))
    m.tube([(1.2, -3.6, 1.2), (4.4, -2.4, 3.0)], 0.6, "RUST", sides=8, caps=True)
    m.tube([(0.6, -3.83, 0.87), (1.2, -3.6, 1.2)], 0.8, "HULL_DARK", sides=8, caps=True)
    m.rubble([(-2.0, -4.0, 1.4), (1.7, 0.4, 2.0), (4.6, 1.2, 1.7)], "HULL", z=0.4)
    return m


def colony_fortress(lit: bool = True) -> Model:
    """Defence and training. Its shape is a low, thick square with a fat, round bastion on each corner and a drum keep in the yard."""
    m = Model("colony_fortress", FOLDER, 6000)
    m.base(9.6, 9.6, cut=0.6, top="ASH_DARK")
    for x, y, turn, long in ((0, 4.0, 0, 6), (-4.0, 0, 90, 6), (4.0, 0, 90, 6), (-2.5, -4.0, 0, 2), (2.5, -4.0, 0, 2)):
        m.box((long, 2.1, 2.6), (x, y, 0.3), "HULL", narrow=(1, 0.65), turn=turn)
        m.box((long, 1.0, 0.3), (x, y, 2.88), "HULL_DARK", turn=turn)
    for x in (-1, 1):
        for y in (-1, 1):
            m.lathe([(2.15, -FOOTING), (2.15, 0.6), (1.75, 3.3), (1.95, 3.3), (1.95, 3.8), (1.45, 3.8), (1.45, 3.4), (0, 3.4)],
                    (x * 3.8, y * 3.8, 0), ["HULL_DARK", "HULL", "HULL_DARK", "HULL_DARK", "HULL", "HULL_DARK", "HULL_DARK"], sides=8)
            m.ribs([(2.2, 0.0), (2.2, 0.6), (1.82, 3.3)], (x * 3.8, y * 3.8, 0), 8, 0.17)
    # The gatehouse.
    m.box((3.4, 2.0, 0.9), (0, -4.0, 2.4), "HULL", top="HULL_DARK", bevel=0.15)
    m.box((3.2, 1.3, 2.1), (0, -4.0, 0.31), "ASH_DARK")
    m.box((1.3, 1.1, 0.12), (0, -4.0, 3.28), "RUST")
    m.box((2.0, 0.14, 0.35), (0, -5.03, 2.7), lamp(lit))
    m.lathe([(1.7, 0.3), (1.5, 2.6), (1.5, 3.0), (0.8, 3.6), (0, 3.7)], (0, 0.5, 0), ["HULL", "RUST", "HULL_DARK", "HULL_DARK"], sides=8)
    m.ribs([(1.75, 0.3), (1.55, 2.6), (1.5, 3.05), (0.8, 3.65)], (0, 0.5, 0), 8, 0.13)
    return m


def colony_fortress_broken() -> Model:
    """The front corner is shot away, and the wall on both sides of it is torn down."""
    m = colony_fortress(lit=False)
    m.name = "colony_fortress_broken"
    cut(m, (0, 0, 3.85), (0.37, -0.35, 1))
    m.rubble([(4.9, -4.6, 1.7), (2.2, -4.7, 1.6), (4.3, -1.4, 1.7), (1.8, -1.6, 1.4)], "HULL", z=0.3)
    m.rubble([(3.4, -3.6, 1.6)], "RUST", z=0.7)
    return m


def door(m: Model, x: float, y: float, z: float, colour: str = "ASH_DARK") -> None:
    """A door for people, who are 2.2 metres tall in the game: a frame, the door, a step and a hood."""
    m.box((1.35, 0.22, 2.6), (x, y, z), "HULL", bevel=0.05)
    m.box((0.98, 0.1, 2.32), (x, y - 0.12, z + 0.02), colour)
    m.box((1.5, 0.6, 0.16), (x, y - 0.35, z), "HULL_DARK", bevel=0.04)
    m.box((1.55, 0.6, 0.18), (x, y - 0.25, z + 2.6), "HULL", bevel=0.05)


def bunkhouse(lit: bool = True) -> Model:
    """A shared home for crews. Its shape is one long, steep plate of armour over a row of four doors."""
    m = Model("bunkhouse", FOLDER, 2500)
    m.base(7.75, 3.75, height=0.4, cut=0.45)
    m.box((7.4, 3.1, 1.0), (0, 0.15, 0.3), "HULL_DARK", narrow=(0.97, 0.93), bevel=0.1)
    m.slab([(-1.25, 0.4), (1.7, 0.4), (1.45, 4.4), (1.2, 4.5), (-1.1, 2.95)], 7.0, (0, 0, 0), "HULL", bevel=0.09)
    m.armour(7.75, (-1.8, 2.82), (1.45, 4.9), (0, 0), thick=0.34, ribs=5, panel=(0.41, 0.42, 0.95, 1.5))
    m.box((7.75, 0.62, 0.6), (0, 1.4, 4.7), "HULL_DARK", narrow=(0.96, 0.6), bevel=0.1)
    for x in (-3.66, -1.83, 0, 1.83, 3.66):
        m.slab([(-1.85, 0.3), (-1.2, 0.3), (-1.15, 3.15), (-1.6, 2.95)], 0.36, (x, 0, 0), "HULL_DARK", bevel=0.08)
    for step in range(4):
        x = -2.74 + step * 1.83
        door(m, x, -1.25, 0.3, lamp(lit) if step == 1 else "ASH_DARK")
    for x in (-2.4, 2.4):
        m.box((1.0, 0.7, 0.55), (x, 1.4, 5.1), "HULL", narrow=(0.8, 0.8), bevel=0.08)
        m.drum(0.26, 0.12, (x, 1.4, 5.65), "ASH_DARK", sides=8)
    m.drum(0.24, 1.2, (3.2, 1.4, 5.0), "HULL_DARK", sides=8)
    return m


def bunkhouse_broken() -> Model:
    """One end is crushed. The doors at the other end still stand."""
    m = bunkhouse(lit=False)
    m.name = "bunkhouse_broken"
    cut(m, (0, 0, 3.0), (0.7, -0.1, 1))
    m.rubble([(2.6, 0.6, 1.4), (1.2, 0.2, 1.1)], "HULL_DARK", z=0.5)
    m.rubble([(3.0, -1.0, 1.1)], "RUST", z=0.4)
    return m


def house(lit: bool = True) -> Model:
    """A family home. Its shape is one steep plate of armour that sheds slag, over a low door and one warm window."""
    m = Model("house", FOLDER, 2500)
    m.base(3.75, 3.75, height=0.4, cut=0.45)
    # The walls lean in from a wide foot. The back is a thick block that the roof rests on.
    m.box((3.5, 3.1, 1.0), (0, 0.15, 0.3), "HULL_DARK", narrow=(0.93, 0.93), bevel=0.1)
    m.slab([(-1.25, 0.4), (1.7, 0.4), (1.45, 4.0), (1.2, 4.1), (-1.1, 2.75)], 3.05, (0, 0, 0), "HULL", bevel=0.09)
    m.armour(3.75, (-1.8, 2.62), (1.45, 4.5), (0, 0), thick=0.34, ribs=3, panel=(0.31, 0.42, 0.95, 1.5))
    m.box((3.75, 0.62, 0.6), (0, 1.4, 4.3), "HULL_DARK", narrow=(0.92, 0.6), bevel=0.1)
    for side in (-1, 1):
        # Thick legs carry the corners of the roof.
        m.slab([(-1.85, 0.3), (-1.2, 0.3), (-1.15, 2.95), (-1.6, 2.75)], 0.36, (side * 1.66, 0, 0), "HULL_DARK", bevel=0.08)
        m.slab([(0.9, 0.3), (1.75, 0.3), (1.5, 4.3), (1.05, 4.1)], 0.36, (side * 1.66, 0, 0), "HULL_DARK", bevel=0.08)
    m.drum(0.24, 1.1, (1.1, 1.4, 4.8), "HULL_DARK", sides=8)
    m.drum(0.36, 0.28, (1.1, 1.4, 5.75), "HULL", sides=8, upper=0.24)
    door(m, -0.75, -1.3, 0.3)
    m.box((1.35, 0.3, 1.25), (0.72, -1.3, 1.1), "HULL_DARK", bevel=0.08)
    m.box((1.08, 0.12, 0.95), (0.72, -1.42, 1.25), lamp(lit))
    m.box((0.08, 0.1, 0.95), (0.72, -1.49, 1.25), "HULL_DARK")
    m.box((1.0, 0.5, 0.55), (0.75, -1.5, 0.4), "HULL", bevel=0.06)
    return m


def house_broken() -> Model:
    """Half the roof is gone, and the chimney lies across the yard."""
    m = house(lit=False)
    m.name = "house_broken"
    cut(m, (0.3, 0, 3.2), (1, -0.1, 1))
    m.box((0.7, 1.9, 0.6), (0.7, -1.2, 0.3), "RUST", turn=65)
    m.rubble([(1.2, 0.2, 0.9), (0.1, 0.4, 0.9)], "HULL_DARK", z=0.6)
    return m


MODELS = [colony_mine, colony_mine_broken, colony_farm, colony_farm_broken, colony_foundry, colony_foundry_broken, colony_university,
          colony_university_broken, colony_fortress, colony_fortress_broken, bunkhouse, bunkhouse_broken, house, house_broken]
