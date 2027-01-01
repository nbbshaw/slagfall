"""The hive: nests, the pods they grow and the watchers they send out.

Grown, not built. Nothing here has a plate, a bolt or a straight edge, so that nobody takes it for the machines.
Every lump and bend comes from `wobble`, which always gives the same answer, so that a rebuild gives the same file.
"""

import math
from itertools import pairwise

import bmesh
from mathutils import Matrix, Vector

from kit import FOOTING, SURFACE, Model, Point


def wobble(angle: float, seed: float) -> float:
    """An uneven wave round a circle, from about -1 to 1. `angle` is in radians."""
    return 0.5 * math.sin(2 * angle + seed) + 0.3 * math.sin(3 * angle + 2.3 * seed) + 0.2 * math.sin(5 * angle + 4.1 * seed)


def grown(name: str, most_triangles: int) -> Model:
    """An empty model whose edges are all shaded soft."""
    m = Model(name, "hive", most_triangles, ("MACHINE",))
    m.soft = math.radians(80)
    # Everything has the rough surface of ash, also the dark holes, which would else look like old steel.
    m.surface = SURFACE["ASH"]
    return m


def skin(m: Model, rows: list[list[Point]], colours: list[str], place: Matrix | None = None) -> None:
    """A closed skin over rings of points, from the lowest to the highest. A ring whose points all meet closes the top."""
    for colour, low, high in zip(colours, rows[:-1], rows[1:], strict=True):
        part = bmesh.new()
        ends = [[part.verts.new(point) for point in row] for row in (low, high)]
        for step in range(len(low)):
            after = (step + 1) % len(low)
            part.faces.new([ends[0][step], ends[0][after], ends[1][after], ends[1][step]])
        bmesh.ops.remove_doubles(part, verts=part.verts[:], dist=1e-5)
        m.add(part, colour, place or Matrix.Identity(4))


def horn(m: Model, path: list[Point], radii: list[float], colour: str, sides: int = 5) -> None:
    """A bent, round branch that gets thinner. Both ends should be inside something, or come to a point."""
    points = [Vector(point) for point in path]
    rows = []
    for index, (point, radius) in enumerate(zip(points, radii, strict=True)):
        way = (points[min(index + 1, len(points) - 1)] - points[max(index - 1, 0)]).normalized()
        side = way.cross(Vector((0, 0, 1)) if abs(way.z) < 0.95 else Vector((1, 0, 0))).normalized()
        other = side.cross(way)
        rows.append([tuple(point + side * radius * math.cos(a) - other * radius * math.sin(a))
                     for a in (2 * math.pi * step / sides for step in range(sides))])
    skin(m, rows, [colour] * (len(rows) - 1))


class Dome:
    """One lump of a nest: a squashed ball with an uneven outline."""

    def __init__(self, at: Point, radius: float, height: float, seed: float) -> None:
        self.at, self.radius, self.height, self.seed = at, radius, height, seed

    def spot(self, angle: float, up: float) -> Vector:
        """A point on its skin. `angle` goes round it and `up` from its edge at 0 to its top at 90, both in degrees."""
        a, b = math.radians(angle), math.radians(up)
        wide = self.radius * (1 + 0.09 * wobble(a, self.seed)) * (1 + 0.05 * math.sin(3 * b + self.seed + 2 * a))
        # A little fuller than a ball, so that it bulges over what it stands on.
        out = wide * math.cos(b) ** 0.8 if up < 90 else 0
        return Vector(self.at) + Vector((out * math.cos(a), out * math.sin(a), self.height * math.sin(b) ** 0.9 if up > 0 else 0))

    def draw(self, m: Model, steps: int, deep: float, tuck: float = 1) -> None:
        """Its skin. Below its edge it goes down for `deep` metres, and narrows to the share `tuck`, so that it swells over the one below."""
        turns = [360 * step / steps for step in range(steps)]
        under = []
        for turn in turns:
            out = (self.spot(turn, 0) - Vector(self.at)) * tuck
            under.append(tuple(Vector(self.at) + out - Vector((0, 0, deep))))
        rows = [under] + [[tuple(self.spot(turn, up)) for turn in turns] for up in (0, 18, 38, 60, 90)]
        skin(m, rows, ["ASH"] * 5)

    def ridges(self, m: Model, turns: list[float], thick: float, lean: float) -> None:
        """Ribs from near its top down to its edge, where each ends in a knob."""
        for number, turn in enumerate(turns):
            bend = lean if number % 2 else -lean
            ways = [(turn + bend * step / 4, up) for step, up in enumerate((72, 52, 32, 12, -1))]
            path = [tuple(self.spot(angle, max(up, 0)) - Vector((0, 0, 0.12 if up < 0 else 0))) for angle, up in ways]
            horn(m, path, [thick * 0.3, thick * 0.75, thick, thick * 1.15, thick * 0.5], "ASH_LIGHT")


def vent(m: Model, dome: Dome, angle: float, up: float, size: float, lit: bool = True) -> None:
    """A hole with a swollen lip. It stands out from the skin, and its inside is dark with one small light at the back."""
    at = dome.spot(angle, up)
    middle = Vector(dome.at) + Vector((0, 0, dome.height * 0.1))
    way = (at - middle).normalized()
    place = Matrix.Translation(at) @ Vector((0, 0, 1)).rotation_difference(way).to_matrix().to_4x4()
    rows = []
    for radius, out in ((1.5, -0.55), (1.2, 0.2), (0.95, 0.42), (0.72, 0.34), (0.5, 0.02), (0, -0.02)):
        rows.append([(radius * size * (1 + 0.12 * wobble(a, angle)) * math.cos(a), radius * size * (1 - 0.12 * wobble(a, angle)) * math.sin(a), out * size)
                     for a in (2 * math.pi * step / 9 for step in range(9))])
    skin(m, rows, ["ASH", "ASH", "ASH_LIGHT", "ASH_DARK", "ASH_DARK"], place)
    if lit:
        bead = [[(r * size * math.cos(a), r * size * math.sin(a), z * size) for a in (2 * math.pi * step / 5 for step in range(5))]
                for r, z in ((0.27, 0.0), (0.2, 0.16), (0, 0.22))]
        skin(m, bead, ["MACHINE"] * 2, place)


def root(m: Model, dome: Dome, angle: float, bend: float, thick: float, reach: float) -> None:
    """A thick root that leaves the lowest dome half way up and grips the ground around it."""
    a, far = (math.radians(turn) for turn in (angle + bend * 0.6, angle + bend))
    path = [tuple(dome.spot(angle, 58)), tuple(dome.spot(angle + bend * 0.2, 34)), tuple(dome.spot(angle + bend * 0.4, 12)),
            (reach * 0.93 * math.cos(a), reach * 0.93 * math.sin(a), 0.3), (reach * 1.12 * math.cos(far), reach * 1.12 * math.sin(far), -0.5)]
    horn(m, path, [thick * 0.35, thick * 0.8, thick, thick * 0.9, thick * 0.15], "ASH_LIGHT")


ROOTS = (-70, -14, 30, 72, 118, 158, 196, 238)


def roots(m: Model, low: Dome, size: float) -> None:
    for number, angle in enumerate(ROOTS):
        root(m, low, angle, 24 if number % 2 else -20, 0.4 * size, 4.2 * size)


def lowest(size: float) -> Dome:
    return Dome((0, 0, 0), 3.7 * size, 2.5 * size, 0.4)


def mound(m: Model, size: float, steps: int) -> list[Dome]:
    """Three domes on a ring of roots. `steps` is how many corners the lowest dome has."""
    domes = [lowest(size)]
    for x, y, z, radius, height, seed in ((-0.55, 0.35, 2.25, 2.55, 2.0, 2.1), (0.35, 0.25, 4.15, 1.55, 1.85, 4.4)):
        domes.append(Dome((x * size, y * size, z * size), radius * size, height * size, seed))
    low, middle, top = domes
    low.draw(m, steps, FOOTING)
    middle.draw(m, steps - 4, 0.8 * size, 0.72)
    top.draw(m, steps - 8, 0.7 * size, 0.68)
    roots(m, low, size)
    middle.ridges(m, [-95, -38, 20, 70, 130, 190, 222], 0.26 * size, 12)
    top.ridges(m, [-130, -45, 15, 80, 150], 0.2 * size, 14)
    for dome, angle, up, wide in ((0, -100, 34, 0.9), (0, -42, 30, 0.72), (0, 212, 30, 0.66), (0, 50, 30, 0.8),
                                  (1, -66, 30, 0.66), (1, -128, 28, 0.6), (1, 100, 32, 0.6), (2, -88, 36, 0.62)):
        vent(m, domes[dome], angle, up, wide * size)
    return domes


def nest() -> Model:
    """Where the hive lives. Signature: a lumpy mound of three stacked domes with dark, swollen holes, on a ring of thick roots."""
    m = grown("nest", 2500)
    mound(m, 1, 20)
    return m


CROWN = 9
GREAT = 1.5


def first_nest() -> Model:
    """The nest that all others came from: half as large again. Signature: a crown of long spikes that spreads from under its top dome."""
    m = grown("first_nest", 6000)
    top = mound(m, GREAT, 26)[2]
    for number in range(CROWN):
        angle = 360 * number / CROWN + 10 + 6 * math.sin(number * 2.4)
        long = 1 + 0.14 * math.sin(number * 3.7)
        a, late = math.radians(angle), math.radians(angle + 7)
        x, y, z = top.at
        path = [(x + out * math.cos(b), y + out * math.sin(b), z + up)
                for out, up, b in ((1.5, -0.3, a), (3.0, 0.1, a), (4.3 * long, 1.1, a), (5.2 * long, 2.5, late), (5.6 * long, 4.2 * long, late))]
        horn(m, path, [0.75, 0.7, 0.52, 0.3, 0.02], "ASH_LIGHT", 6)
    return m


def shell(m: Model, size: float, steps: int) -> None:
    """What is left of a nest: a jagged wall around a hole. Its broken edge is pale, and the inside is dark."""
    low = lowest(size)
    outside: list[list[Point]] = [[], [], [], []]
    inside: list[list[Point]] = [[], [], []]
    for step in range(steps):
        turn = 360 * step / steps
        # Teeth of uneven height, like a broken egg, and a slow wave that makes one side higher than the other.
        high = (1.5 + 0.6 * wobble(math.radians(turn), 1.7) + 0.75 * math.sin(step * 2.2) + 0.25 * math.sin(step * 5.1)) * size ** 0.5
        high = max(high, 0.55)
        edge = low.spot(turn, 0)
        way = Vector((edge.x, edge.y, 0)).normalized()
        wide = edge.length
        for row, (share, z) in zip(outside, ((1, -FOOTING), (1, 0), (0.96, high * 0.5), (0.97 - 0.07 * high, high)), strict=True):
            row.append(tuple(way * wide * share + Vector((0, 0, z))))
        for row, (share, z) in zip(inside, ((0.91 - 0.07 * high, high * 0.95), (0.8, 0.3), (0, 0.15)), strict=True):
            row.append(tuple(way * wide * share + Vector((0, 0, z))))
    skin(m, outside + inside, ["ASH", "ASH", "ASH", "ASH_LIGHT", "ASH_DARK", "ASH_DARK"])


def shard(m: Model, at: Point, size: float, turn: float, lean: float) -> None:
    """A curved piece of a dome that fell inside or beside the wall."""
    rows = [[(x * size, (y + bulge) * size, z * size) for x, y in ((-0.9 * wide, 0), (0, -0.3), (0.9 * wide, 0), (0.5 * wide, 0.22), (-0.5 * wide, 0.22))]
            for z, wide, bulge in ((-0.4, 0.8, 0), (0.5, 1, -0.12), (1.1, 0.6, 0), (1.6, 0, 0.3))]
    place = Matrix.Translation(at) @ Matrix.Rotation(math.radians(turn), 4, "Z") @ Matrix.Rotation(math.radians(lean), 4, "X")
    skin(m, rows, ["ASH", "ASH", "ASH_LIGHT"], place)


def stumps(m: Model, size: float) -> None:
    """The roots of a dead nest. They lean on the wall instead of on the dome that is gone."""
    low = lowest(size)
    for number, angle in enumerate(ROOTS):
        a, late = math.radians(angle), math.radians(angle + (14 if number % 2 else -12))
        wide = low.spot(angle, 0).length
        path = [(wide * 0.9 * math.cos(a), wide * 0.9 * math.sin(a), 1.15 * size ** 0.5), (wide * 1.05 * math.cos(a), wide * 1.05 * math.sin(a), 0.7),
                (wide * 1.18 * math.cos(late), wide * 1.18 * math.sin(late), 0.15), (wide * 1.36 * math.cos(late), wide * 1.36 * math.sin(late), -0.1)]
        horn(m, path, [0.1, 0.34 * size, 0.26 * size, 0.03], "ASH_LIGHT")


def nest_broken() -> Model:
    """A dead nest: a jagged shell about 2 metres high. It has no lights, so that it shows as dead by itself."""
    m = grown("nest_broken", 2500)
    shell(m, 1, 26)
    stumps(m, 1)
    for at, size, turn, lean in (((-0.9, 0.7, 0.2), 1.1, 30, -38), ((1.2, -0.3, 0.2), 0.85, 150, -48), ((0.2, -1.6, 0.2), 0.7, 260, -42), ((3.9, -3.0, 0.0), 0.7, 40, -50)):
        shard(m, at, size, turn, lean)
    return m


def first_nest_broken() -> Model:
    """The first nest, dead: a larger shell, with the spikes of its crown fallen around it and one still standing."""
    m = grown("first_nest_broken", 6000)
    shell(m, GREAT, 34)
    stumps(m, GREAT)
    for at, size, turn, lean in (((-1.5, 1.2, 0.2), 1.6, 30, -38), ((2.0, -0.4, 0.2), 1.3, 150, -48), ((0.2, -2.6, 0.2), 1.0, 260, -42)):
        shard(m, at, size, turn, lean)
    # Each fallen spike lies over the wall, from inside the shell to the ground outside.
    for angle, bend in ((-62, 12), (8, -14), (64, 10), (140, -12), (205, 14)):
        a, late = math.radians(angle), math.radians(angle + bend)
        path = [(1.9 * math.cos(a), 1.9 * math.sin(a), 1.0), (2.3 * math.cos(a), 2.3 * math.sin(a), 1.25), (4.4 * math.cos(a), 4.4 * math.sin(a), 2.5),
                (6.2 * math.cos(late), 6.2 * math.sin(late), 1.7), (7.6 * math.cos(late), 7.6 * math.sin(late), 0.1)]
        horn(m, path, [0.12, 0.62, 0.6, 0.4, 0.03], "ASH_LIGHT", 6)
    horn(m, [(-0.6, 0.8, 0.0), (-0.9, 1.1, 1.6), (-0.6, 1.7, 3.0), (0.2, 2.2, 3.9)], [0.85, 0.65, 0.36, 0.02], "ASH_LIGHT", 6)
    return m


def pod() -> Model:
    """What a nest grows. The game scales it from small to full size. Signature: a smooth egg."""
    m = grown("pod", 300)
    m.grain = 2
    rows = []
    for radius, z in ((0.3, -0.35), (0.44, 0.05), (0.56, 0.42), (0.52, 0.85), (0.33, 1.27), (0, 1.5)):
        rows.append([(radius * math.cos(a), radius * math.sin(a), z) for a in (2 * math.pi * step / 14 for step in range(14))])
    # A paler cap, where it will open.
    skin(m, rows, ["ASH", "ASH", "ASH", "ASH", "ASH_LIGHT"])
    return m


def watcher() -> Model:
    """Flies over and looks. The middle of its body is on the origin. Signature: a flat diamond with two swept wings."""
    m = grown("watcher", 300)
    m.grain = 2
    # The body: wide in the middle and pointed at both ends, where the front faces -Y.
    outline = ((0, -0.62), (0.2, -0.3), (0.32, 0.02), (0.18, 0.36), (0, 0.72), (-0.18, 0.36), (-0.32, 0.02), (-0.2, -0.3))
    skin(m, [[(x * share, y * share, z) for x, y in outline] for share, z in ((0, -0.13), (0.7, -0.08), (1, 0), (0.62, 0.11), (0, 0.16))],
         ["ASH", "ASH", "ASH", "ASH_LIGHT"])
    for side in (-1, 1):
        # Each wing is a thin, bent blade: low at its tip, which points back.
        rows = []
        for x, front, back, z, thick in ((0.16, -0.3, 0.3, 0.02, 0.05), (0.55, -0.26, 0.26, 0.14, 0.04), (0.85, 0.0, 0.4, 0.1, 0.03), (1.02, 0.5, 0.52, -0.04, 0.005)):
            ring = [(side * x, front, z), (side * x, (front + back) / 2, z + thick), (side * x, back, z), (side * x, (front + back) / 2, z - thick)]
            rows.append(ring if side < 0 else ring[::-1])
        skin(m, rows, ["ASH", "ASH", "ASH_LIGHT"])
        m.add(bead(0.075), "MACHINE", Matrix.Translation((side * 0.13, -0.3, 0.075)))
    return m


def bead(size: float) -> bmesh.types.BMesh:
    """One small round eye."""
    part = bmesh.new()
    bmesh.ops.create_icosphere(part, subdivisions=1, radius=size)
    return part


MODELS = [nest, nest_broken, first_nest, first_nest_broken, pod, watcher]
