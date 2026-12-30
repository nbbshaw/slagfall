"""Belts, pipes and roads, one tile each.

A piece faces the front, -Y here and +Z in the game. Things come in at the back edge and go out at the front edge,
unless its text says otherwise. On sloping land the game shears each piece to fit its tile. Left and right are those of somebody who walks along with the load, so left is +X.

At every tile edge a belt, a pipe or a road has one fixed outline: RAILS, TRENCH or ROAD. Any two pieces of one kind
therefore meet without a gap or a step. Pipes and roads have no arrows, so one corner turned round fits every bend.
"""

import math

import bmesh
from kit import Model
from mathutils import Matrix, Vector

TILE = 4.0
EDGE = TILE / 2
BED = 0.55
WIDE = 1.9

# Outlines across a piece as (sideways, up), from its left side over the top to its right side, with a colour for each part.
# The belt's outline is the same as that of the boxes in belt_straight.
RAIL = WIDE / 2 + 0.22
RAILS = [(RAIL, 0.3), (RAIL, 0.8), (WIDE / 2, 0.8), (WIDE / 2, BED), (-WIDE / 2, BED), (-WIDE / 2, 0.8), (-RAIL, 0.8), (-RAIL, 0.3)]
RAIL_PAINT = ["HULL", "HULL", "HULL", "ASH_DARK", "HULL", "HULL", "HULL"]
# Loose ground over a trench, with the back of the pipe showing.
FILL = 0.15
BANK = 0.7
PIPE = [(0.4, FILL), (0.24, 0.5), (-0.24, 0.5), (-0.4, FILL)]
TRENCH = [(0.85, -1.0), (BANK, FILL), *PIPE, (-BANK, FILL), (-0.85, -1.0)]
TRENCH_PAINT = ["ASH_DARK", "ASH_DARK", "HULL", "HULL", "HULL", "ASH_DARK", "ASH_DARK"]
# A road is a dark bed with pale plates on it. Its joints hide the seams between tiles.
ROAD = 1.7
LOW, HIGH, SKIRT = 0.08, 0.14, -1.2
PLATE = 1.35
JOINT = 0.09

Spot = tuple[float, float, float]
Step = tuple[Spot, tuple[float, float]]


def sweep(m: Model, path: list[Step], outline: list[tuple[float, float]], paint: str | list[str], *,
          first: str | None = None, last: str | None = None) -> None:
    """Pulls an open outline along a path of (place, way it runs). Cuts stay upright, so a slope meets a flat piece exactly.

    `first` and `last` are the colours of its two ends. Without one, that end stays open.
    """
    paint = [paint] * (len(outline) - 1) if isinstance(paint, str) else paint
    cuts = []
    for place, (x, y) in path:
        left = Vector((-y, x, 0)).normalized()
        cuts.append([Vector(place) + left * side + Vector((0, 0, up)) for side, up in outline])
    for colour in sorted(set(paint)):
        part = bmesh.new()
        for near, far in zip(cuts, cuts[1:]):
            for step, own in enumerate(paint):
                if own == colour:
                    part.faces.new([part.verts.new(p) for p in (near[step], near[step + 1], far[step + 1], far[step])])
        m.add(part, colour, Matrix.Identity(4))
    for colour, cut in ((first, cuts[0][::-1]), (last, cuts[-1])):
        if colour:
            sheet(m, cut, colour)


def sheet(m: Model, points: list, colour: str) -> None:
    """One flat face. Seen from its visible side, its corners run against the clock."""
    part = bmesh.new()
    part.faces.new([part.verts.new(point) for point in points])
    m.add(part, colour, Matrix.Identity(4))


def ahead(*places: tuple[float, float]) -> list[Step]:
    """A path straight to the front, through every (y, height)."""
    return [((0, y, z), (0, -1)) for y, z in places]


def bend(side: int, *, start: float = 0, end: float = 90, parts: int = 4) -> list[Step]:
    """A quarter turn from the back edge to the left edge (side 1) or the right edge (side -1), or a piece of it."""
    path = []
    for part in range(parts + 1):
        a = math.radians(start + (end - start) * part / parts)
        path.append(((side * EDGE * (1 - math.cos(a)), EDGE - EDGE * math.sin(a), 0), (side * math.sin(a), -math.cos(a))))
    return path


def arrow(m: Model, place: Spot, way: tuple[float, float], *, rise: float = 0, size: float = 1) -> None:
    """The mark that shows which way a belt runs. It floats just over the bed, and `rise` tilts it for a slope."""
    along = Vector((*way, 0)).normalized()
    left = Vector((-along.y, along.x, 0))
    along.z = rise
    for side in (1, -1):
        points = [(0, 0.35), (0, 0.05), (side * 0.7, -0.65), (side * 0.7, -0.35)]
        corners = [Vector(place) + (left * a + along * b) * size + Vector((0, 0, BED + 0.03)) for a, b in points]
        sheet(m, corners[::-side], "HULL_DARK")


def foot(m: Model, x: float, y: float, top: float = BED - 0.2, turn: float = 0) -> None:
    m.box((WIDE - 0.3, 0.35, top + 1.65), (x, y, -1.65), "HULL", turn=turn)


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


def belt_corner(name: str, side: int) -> Model:
    m = Model(name, "supply", 100)
    sweep(m, bend(side), RAILS, RAIL_PAINT, first="HULL_DARK", last="HULL_DARK")
    for place, way in bend(side, start=29, end=68, parts=1):
        arrow(m, place, way)
    for (x, y, _), way in bend(side, start=28, end=62, parts=1):
        foot(m, x, y, turn=math.degrees(math.atan2(way[1], way[0])) + 90)
    return m


def belt_corner_left() -> Model:
    """In at the back edge, out at the left edge (+X)."""
    return belt_corner("belt_corner_left", 1)


def belt_corner_right() -> Model:
    """In at the back edge, out at the right edge (-X)."""
    return belt_corner("belt_corner_right", -1)


# How far the bridge of a crossing climbs above the other belt. The tallest load has to pass under it.
BRIDGE = 1.25


def bridge(m: Model) -> None:
    """The belt that humps over another one, on a pier at each side."""
    top = RAIL + 0.03
    path = [((x, 0, z), (1, 0)) for x, z in ((-EDGE, 0), (-top, BRIDGE), (top, BRIDGE), (EDGE, 0))]
    sweep(m, path, RAILS, ["RUST", *RAIL_PAINT[1:-1], "RUST"], first="HULL_DARK", last="HULL_DARK")
    # The bridge stands on a pier at each side of the low belt.
    for side in (-1, 1):
        m.slab([(side * EDGE, -1.65), (side * EDGE, 0.31), (side * top, 0.31 + BRIDGE), (side * top, -1.65)],
               1.9, (0, 0, 0), "HULL_DARK", along="y")
    arrow(m, (0, 0, BRIDGE), (1, 0))


def belt_crossing() -> Model:
    """Two belts that do not mix. The low one runs from the back to the front, and the other one humps over it
    from right to left (-X to +X).

    Its shape is the hump with rust-coloured sides. One version is enough: turned round, it serves every pair of ways, if the game
    may choose which belt goes over.
    """
    m = Model("belt_crossing", "supply", 180)
    sweep(m, ahead((EDGE, 0), (-EDGE, 0)), RAILS, RAIL_PAINT, first="HULL_DARK", last="HULL_DARK")
    bridge(m)
    for y in (1.62, -1.55):
        arrow(m, (0, y, 0), (0, -1), size=0.6)
    return m


def belt_end() -> Model:
    """In at the back edge. The belt stops at a roller, and a chute between two wide cheeks tips the load over the front edge."""
    m = Model("belt_end", "supply", 100)
    sweep(m, ahead((EDGE, 0), (-0.7, 0)), RAILS, RAIL_PAINT, first="HULL_DARK", last="HULL_DARK")
    arrow(m, (0, 1, 0), (0, -1))
    foot(m, 0, 1)
    m.drum(0.3, 2.3, (0, -0.72, 0.5), "RUST", sides=6, axis="x")
    m.slab([(-EDGE, -1.65), (-EDGE, 0.2), (-0.7, 0.5), (-0.7, -1.65)], 2.1, (0, 0, 0), "HULL_DARK", top="ASH_DARK")
    for side in (-1, 1):
        m.slab([(-EDGE, -1.65), (-EDGE, 0.75), (-1.5, 1.25), (0.1, 1.25), (0.1, -1.65)], 0.5, (side * 1.42, 0, 0), "HULL")
    return m


def belt_broken() -> Model:
    """In at the back edge, out at the front edge, with a hole between: both ends have buckled into the ground."""
    m = Model("belt_broken", "supply", 100)
    back = [((0, EDGE, 0), (0, -1)), ((0, 1.5, 0.05), (0, -1)), ((0.2, 0.95, -0.6), (0.35, -1))]
    front = [((-0.25, -1.05, -0.6), (0.4, -1)), ((0, -1.55, 0.2), (-0.1, -1)), ((0, -EDGE, 0), (0, -1))]
    sweep(m, back, RAILS, RAIL_PAINT, first="HULL_DARK", last="HULL_DARK")
    sweep(m, front, RAILS, RAIL_PAINT, first="HULL_DARK", last="HULL_DARK")
    # A rail torn off, and a lump of the bed.
    m.box((0.3, 1.7, 0.3), (1.6, -0.1, 0.0), "HULL", turn=-22)
    m.rubble([(-1.35, 0.25, 0.9)], "RUST")
    return m


def corner_broken(name: str, side: int) -> Model:
    m = Model(name, "supply", 100)
    back = [*bend(side, end=22, parts=1), ((side * 0.45, 0.75, -0.6), (side * 0.6, -1))]
    front = [((side * 0.95, 0.3, -0.6), (1.0 * side, -0.35)), *bend(side, start=68, parts=1)]
    for path in (back, front):
        sweep(m, path, RAILS, RAIL_PAINT, first="HULL_DARK", last="HULL_DARK")
    m.box((0.3, 1.5, 0.3), (-side * 0.75, -0.35, 0.0), "HULL", turn=side * 50)
    m.rubble([(side * 0.45, -0.75, 0.9)], "RUST")
    return m


def belt_corner_left_broken() -> Model:
    """In at the back edge, out at the left edge (+X), with a hole in the bend."""
    return corner_broken("belt_corner_left_broken", 1)


def belt_corner_right_broken() -> Model:
    """In at the back edge, out at the right edge (-X), with a hole in the bend."""
    return corner_broken("belt_corner_right_broken", -1)


def belt_crossing_low_broken() -> Model:
    """A crossing whose low belt is cut: its two ends have dropped into the ground beside the bridge."""
    m = Model("belt_crossing_low_broken", "supply", 180)
    bridge(m)
    sweep(m, [((0, EDGE, 0), (0, -1)), ((0.1, 1.2, -0.75), (0.2, -1))], RAILS, RAIL_PAINT, first="HULL_DARK", last="HULL_DARK")
    sweep(m, [((-0.1, -1.2, -0.75), (0.2, -1)), ((0, -EDGE, 0), (0, -1))], RAILS, RAIL_PAINT, first="HULL_DARK", last="HULL_DARK")
    m.box((0.3, 1.5, 0.3), (0.5, -1.5, 0.15), "HULL", turn=62)
    m.rubble([(-0.5, 1.5, 0.9), (-0.6, -1.5, 0.8)], "RUST", z=0.1)
    return m


def belt_crossing_high_broken() -> Model:
    """A crossing whose bridge is cut: two torn ramps end in the air, and the low belt runs on between them."""
    m = Model("belt_crossing_high_broken", "supply", 180)
    sweep(m, ahead((EDGE, 0), (-EDGE, 0)), RAILS, RAIL_PAINT, first="HULL_DARK", last="HULL_DARK")
    paint = ["RUST", *RAIL_PAINT[1:-1], "RUST"]
    sweep(m, [((-EDGE, 0, 0), (1, 0)), ((-1.35, 0, 0.95), (1, 0.25))], RAILS, paint, first="HULL_DARK", last="ASH_DARK")
    sweep(m, [((1.45, 0, 0.8), (1, -0.25)), ((EDGE, 0, 0), (1, 0))], RAILS, paint, first="ASH_DARK", last="HULL_DARK")
    for side in (-1, 1):
        m.slab([(side * EDGE, -1.65), (side * EDGE, 0.31), (side * 1.45, 1.1), (side * 1.45, -1.65)], 1.9, (0, 0, 0), "HULL_DARK", along="y")
    for y in (1.2, -1.1):
        arrow(m, (0, y, 0), (0, -1), size=0.8)
    m.rubble([(1.6, 1.5, 0.8), (-1.6, -1.5, 0.7)], "RUST")
    return m


def collar(m: Model, y: float) -> None:
    """A joint of the pipe. In a row, they make a dotted line that no belt has."""
    sweep(m, ahead((y + 0.3, 0), (y - 0.3, 0)), [(0.55, 0.1), (0.36, 0.62), (-0.36, 0.62), (-0.55, 0.1)], "RUST",
          first="RUST", last="RUST")


def pipe_straight() -> Model:
    """Joins the back and front edges. A narrow, dark strip of loose ground with the back of a pale pipe along its middle."""
    m = Model("pipe_straight", "supply", 100)
    sweep(m, ahead((EDGE, 0), (-EDGE, 0)), TRENCH, TRENCH_PAINT, first="ASH_DARK", last="ASH_DARK")
    collar(m, 0)
    return m


def pipe_corner() -> Model:
    """Joins the back edge and the left edge (+X). Turned round, it fits every bend."""
    m = Model("pipe_corner", "supply", 100)
    sweep(m, bend(1), TRENCH, TRENCH_PAINT, first="ASH_DARK", last="ASH_DARK")
    return m


def pipe_crossing() -> Model:
    """Two pipes that do not mix. The one from back to front stays on top under a long clamp, and the other one dives below it."""
    m = Model("pipe_crossing", "supply", 100)
    sweep(m, ahead((EDGE, 0), (-EDGE, 0)), TRENCH, TRENCH_PAINT, first="ASH_DARK", last="ASH_DARK")
    for side in (-1, 1):
        way = (-side, 0)
        ground = [((side * EDGE, 0, 0), way), ((side * BANK, 0, 0), way)]
        sweep(m, ground, [TRENCH[0], TRENCH[1], TRENCH[-2], TRENCH[-1]], "ASH_DARK", first="ASH_DARK")
        sweep(m, [((side * EDGE, 0, 0), way), ((side * 1.35, 0, 0), way), ((side * 0.8, 0, -0.4), way)], PIPE, "HULL", first="HULL")
    m.box((1.15, 1.7, 0.62), (0, 0, 0.1), "RUST", narrow=(0.65, 0.8))
    return m


def pipe_end() -> Model:
    """In at the back edge. The pipe rises out of a block, bends to the front edge, and has a big valve wheel on top."""
    m = Model("pipe_end", "supply", 100)
    sweep(m, ahead((EDGE, 0), (0.9, 0)), TRENCH, TRENCH_PAINT, first="ASH_DARK")
    m.box((1.9, 1.9, 1.6), (0, 0.2, -1.0), "HULL_DARK")
    m.tube([(0, 0.2, 0.5), (0, 0.2, 1.3), (0, -1.7, 1.3)], 0.4, "HULL")
    m.drum(0.58, 0.4, (0, -EDGE + 0.2, 1.3), "RUST", axis="y", sides=5)
    m.drum(0.9, 0.16, (0, 0.2, 2.1), "HULL", sides=7)
    m.drum(0.35, 0.8, (0, 0.2, 1.6), "RUST", sides=4)
    return m


def pipe_broken() -> Model:
    """Joins the back and front edges, with a black hole between where the torn ends of the pipe stick up."""
    m = Model("pipe_broken", "supply", 100)
    m.drum(1.45, 1.05, (0, 0, -1.0), "ASH_DARK", sides=7)
    for side in (-1, 1):
        way = (0, -side)
        sweep(m, [((0, side * EDGE, 0), way), ((0, side * 1.05, 0), way)], [TRENCH[0], TRENCH[1], TRENCH[-2], TRENCH[-1]], "ASH_DARK",
              first="ASH_DARK", last="ASH_DARK")
        sweep(m, [((0, side * EDGE, 0), way), ((0, side * 1.25, 0), way), ((side * 0.3, side * 0.55, 0.75), way)],
              [(0.4, FILL), (0.24, 0.5), (-0.24, 0.5), (-0.4, FILL)], "HULL", first="HULL", last="ASH_DARK")
    m.rubble([(1.25, 0.35, 0.9), (-1.2, -0.3, 0.8)], "RUST")
    return m


def road_bed(m: Model, outline: list[tuple[float, float]], top: float = LOW, colour: str = "HULL") -> None:
    m.slab(outline, top - SKIRT, (0, 0, SKIRT), colour, along="z")


def plate(m: Model, width: float, length: float, x: float, y: float) -> None:
    m.box((width, length, HIGH - LOW + 0.03), (x, y, LOW - 0.03), "HULL_DARK")


def junction(m: Model, sides: tuple[int, ...]) -> None:
    """The bed and the one big plate of a junction. `sides` says which sides are open, besides the back and the front: 1 for left, -1 for right."""
    bed, top = [], []
    for side in (1, -1):
        far = EDGE - JOINT
        if side in sides:
            bed += [(side * ROAD, -side * EDGE), (side * EDGE, -side * ROAD), (side * EDGE, side * ROAD), (side * ROAD, side * EDGE)]
            top += [(side * PLATE, -side * far), (side * PLATE, -side * PLATE), (side * far, -side * PLATE),
                    (side * far, side * PLATE), (side * PLATE, side * PLATE), (side * PLATE, side * far)]
        else:
            bed += [(side * ROAD, -side * EDGE), (side * ROAD, side * EDGE)]
            top += [(side * PLATE, -side * far), (side * PLATE, side * far)]
    road_bed(m, bed)
    m.slab(top, HIGH - LOW + 0.03, (0, 0, LOW - 0.03), "HULL_DARK", along="z")


def road_straight() -> Model:
    """Joins the back and front edges. Wide, flat, dark plates, with a thin pale edge and a joint across every 2 m."""
    m = Model("road_straight", "supply", 100)
    road_bed(m, [(ROAD, -EDGE), (ROAD, EDGE), (-ROAD, EDGE), (-ROAD, -EDGE)])
    for y in (-1, 1):
        plate(m, 2 * PLATE, EDGE - 2 * JOINT, 0, y)
    return m


def road_corner() -> Model:
    """Joins the back edge and the left edge (+X). Turned round, it fits every bend."""
    m = Model("road_corner", "supply", 100)
    sweep(m, bend(1), [(ROAD, SKIRT), (ROAD, LOW), (-ROAD, LOW), (-ROAD, SKIRT)], "HULL", first="HULL", last="HULL")
    gap = math.degrees(JOINT / EDGE)
    for start in (0, 45):
        path = bend(1, start=start + gap, end=start + 45 - gap, parts=2)
        sweep(m, path, [(PLATE, LOW - 0.03), (PLATE, HIGH), (-PLATE, HIGH), (-PLATE, LOW - 0.03)], "HULL_DARK", first="HULL_DARK", last="HULL_DARK")
    return m


def road_t() -> Model:
    """Joins the back, front and left (+X) edges with one big plate."""
    m = Model("road_t", "supply", 100)
    junction(m, (1,))
    return m


def road_crossing() -> Model:
    """Joins all four edges with one big plate."""
    m = Model("road_crossing", "supply", 100)
    junction(m, (1, -1))
    return m


def road_end() -> Model:
    """In at the back edge. The road stops short of the front edge, between two low, rust-coloured kerbs."""
    m = Model("road_end", "supply", 100)
    road_bed(m, [(ROAD, EDGE), (-ROAD, EDGE), (-ROAD, -1.0), (-1.0, -1.7), (1.0, -1.7), (ROAD, -1.0)])
    plate(m, 2 * PLATE, EDGE - 2 * JOINT, 0, 1)
    m.slab([(PLATE, -JOINT), (-PLATE, -JOINT), (-PLATE, -0.85), (-0.85, -1.35), (0.85, -1.35), (PLATE, -0.85)],
           HIGH - LOW + 0.03, (0, 0, LOW - 0.03), "HULL_DARK", along="z")
    for side in (-1, 1):
        m.box((0.3, 2.2, 1.75), (side * 1.85, -0.85, SKIRT), "RUST")
    return m


def road_broken() -> Model:
    """Joins the back and front edges, with a black crater between. The plates at its rim are cracked and stand up."""
    m = Model("road_broken", "supply", 100)
    m.drum(1.75, 1.24, (0.1, 0, SKIRT), "ASH_DARK", sides=7)
    road_bed(m, [(ROAD, EDGE), (-ROAD, EDGE), (-ROAD, 0.75), (-0.5, 1.35), (0.4, 0.95), (ROAD, 1.45)])
    road_bed(m, [(-ROAD, -EDGE), (ROAD, -EDGE), (ROAD, -0.8), (0.7, -1.35), (-0.5, -0.95), (-ROAD, -1.4)])
    for side in (-1, 1):
        plate(m, 2 * PLATE, 0.3, 0, side * (EDGE - JOINT - 0.15))
        # A plate that the blast has tipped up, with its broken edge over the crater.
        m.slab([(0.95, 0.06), (0.25, 0.75), (0.1, 0.65), (0.75, 0.0)], 1.3, (side * 0.7, 0, 0), "HULL_DARK", turn=90 - side * 90 + 14)
    return m


MODELS = [belt_straight, belt_corner_left, belt_corner_right, belt_crossing, belt_end,
          belt_broken, belt_corner_left_broken, belt_corner_right_broken, belt_crossing_low_broken, belt_crossing_high_broken,
          pipe_straight, pipe_corner, pipe_crossing, pipe_end, pipe_broken,
          road_straight, road_corner, road_t, road_crossing, road_end, road_broken]
