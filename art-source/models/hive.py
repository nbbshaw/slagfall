"""The hive: nests, the pods they grow and the watchers they send out.

Grown, not built. Nothing here has a plate, a bolt or a straight edge, so that nobody takes it for the machines.
Every lump and bend comes from `wobble`, which always gives the same answer, so that a rebuild gives the same file.
"""

import math
from itertools import pairwise

import bmesh
from mathutils import Matrix, Vector

from kit import FOOTING, Model, Point


def wobble(angle: float, seed: float) -> float:
    """An uneven wave round a circle, from about -1 to 1. `angle` is in radians."""
    return 0.5 * math.sin(2 * angle + seed) + 0.3 * math.sin(3 * angle + 2.3 * seed) + 0.2 * math.sin(5 * angle + 4.1 * seed)


def grown(name: str, most_triangles: int) -> Model:
    """An empty model whose edges are all shaded soft."""
    m = Model(name, "hive", most_triangles, ("MACHINE",))
    m.soft = math.radians(80)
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


def nest() -> Model:
    """Where the hive lives. Signature: a lumpy mound of three stacked domes with dark, swollen holes, on a ring of thick roots."""
    m = grown("nest", 2500)
    low, middle, top = domes = [Dome((0, 0, 0), 3.7, 2.5, 0.4), Dome((-0.55, 0.35, 2.25), 2.55, 2.0, 2.1), Dome((0.35, 0.25, 4.15), 1.55, 1.85, 4.4)]
    low.draw(m, 20, FOOTING)
    middle.draw(m, 16, 0.8, 0.72)
    top.draw(m, 12, 0.7, 0.68)
    for number, angle in enumerate((-70, -14, 30, 72, 118, 158, 196, 238)):
        root(m, low, angle, 24 if number % 2 else -20, 0.4, 4.2)
    middle.ridges(m, [-95, -38, 20, 70, 130, 190, 222], 0.26, 12)
    top.ridges(m, [-130, -45, 15, 80, 150], 0.2, 14)
    for dome, angle, up, size in ((0, -100, 34, 0.9), (0, -42, 30, 0.72), (0, 212, 30, 0.66), (0, 50, 30, 0.8),
                                  (1, -66, 30, 0.66), (1, -128, 28, 0.6), (1, 100, 32, 0.6), (2, -88, 36, 0.62)):
        vent(m, domes[dome], angle, up, size)
    return m


MODELS = [nest]
