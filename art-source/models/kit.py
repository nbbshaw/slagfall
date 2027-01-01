"""The shapes that every Blender model in this folder is built from.

Blender runs as a Python module, so no window is needed: pip install bpy numpy pillow.
Work in Blender's directions: 1 unit is 1 metre, Z is up, the front faces -Y, and the
ground is at 0. save() turns that into the game's directions, where the front faces +Z.

Every shape takes the name of a colour in game/art/palette.gd. LAMP gives off light.
A shape stands on `at`, the middle of its underside, unless it says otherwise.
"""

import math
from itertools import pairwise
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from repaint import ART, Writer, places_in, read_palette  # noqa: E402

# These give off light. The slag has to, so that its colour tells its heat in any light.
GLOW = ["LAMP", "SLAG_CORE", "SLAG", "SLAG_DULL"]
# These colours mean something in the game. A model needs a reason to use one.
WITH_MEANING = {"SLAG_CORE", "SLAG", "SLAG_DULL", "DANGER", "SHIELD", "MACHINE"}
# How far a building reaches below the ground, so that no gap shows on a slope.
FOOTING = 3.0
# Which layer of surface.png covers each colour. The rest are painted steel. PLAIN ones carry a meaning and stay clean.
SURFACE = {"HULL_DARK": 1, "ASH_DARK": 1, "ASH": 2, "ASH_LIGHT": 2, "DUST": 2}
# Soot on steel that stands outside for years: how much light each colour keeps. Bare, scraped edges stay bright. The palette's own HULL reads
# as clean and new from above. Near the ground it is darker still, so that the walls rise out of their own dirt.
SOOT = {"HULL": 0.6, "HULL_DARK": 0.5, "PAINT": 0.85, "SLAG_COLD": 0.85, "OLD_RUST": 0.85, "PLANT": 0.45}
DIRTY, CLEAN = 0.6, 4.0
CLOTH, PLATES, PLAIN = 3, 4, 5
# Faces that meet at a smaller angle than this look like one round surface.
ROUND = math.radians(35)
Point = tuple[float, float, float]


class Model:
    """One model, drawn in one call. `meaning` lists the colours with a meaning it may use."""

    def __init__(self, name: str, folder: str, most_triangles: int, meaning: tuple[str, ...] = (), *, grain: float = 1,
                 sharp: bool = False) -> None:
        """`grain` makes the surface finer, for small models. `sharp` leaves every edge uncut, for machines and tiles that repeat."""
        # While `scraped` is true, new parts show bare, bright metal all over, like an edge that slag has scraped.
        self.scraped, self.sharp, self.sooty = False, sharp, True
        self.grain, self.surface, self.longest, self.least_light = grain, None, 2.2, 0.25
        # Faces that meet at a smaller angle than `soft` are shaded as one round surface. Raise it for things that have grown.
        self.soft = ROUND
        self.name, self.folder, self.most_triangles = name, folder, most_triangles
        self.meaning = set(meaning)
        self.colours = list(read_palette())
        self.whole = bmesh.new()

    def add(self, part: bmesh.types.BMesh, colour: str, place: Matrix, top: str | None = None, bevel: float = 0) -> None:
        """Puts a finished part in its place. `top` is another colour for faces that point up."""
        for name in (colour, top or colour):
            if name in WITH_MEANING - self.meaning:
                raise ValueError(f"{self.name} may not use {name}, because it has a meaning")
        worn = part.faces.layers.int.new("worn")
        if bevel:
            # Nobody sees the edges that everything stands on.
            floor = min(corner.co.z for corner in part.verts) + 1e-4
            edges = [edge for edge in part.edges if edge.calc_face_angle(0) > ROUND and any(v.co.z > floor for v in edge.verts)]
            cut = bmesh.ops.bevel(part, geom=edges, offset=bevel, segments=1, affect="EDGES", clamp_overlap=True)
            for face in cut["faces"]:
                face[worn] = 1
        for face in part.faces if self.scraped else ():
            face[worn] = 1
        part.transform(place)
        if place.determinant() < 0:
            bmesh.ops.reverse_faces(part, faces=part.faces[:])
        part.normal_update()
        paint = part.faces.layers.int.get("paint")
        for face in part.faces:
            face.material_index = self.colours.index(top if top and face.normal.z > 0.7 else colour)
            if paint and face[paint]:
                face.material_index = face[paint] - 1
        cover(part)
        kind = part.faces.layers.int.new("kind")
        for face in part.faces:
            face[kind] = SURFACE.get(self.colours[face.material_index], 0) if self.surface is None else self.surface
        mesh = bpy.data.meshes.new("part")
        part.to_mesh(mesh)
        part.free()
        self.whole.from_mesh(mesh)
        bpy.data.meshes.remove(mesh)

    def box(self, size: Point, at: Point, colour: str, *, top: str | None = None, bevel: float | None = None,
            narrow: tuple[float, float] = (1, 1), shift: tuple[float, float] = (0, 0), turn: float = 0) -> None:
        """A block. `narrow` scales its upper side, `shift` moves it, and `turn` is in degrees."""
        part = bmesh.new()
        bmesh.ops.create_cube(part, size=1)
        for corner in part.verts:
            upper = corner.co.z > 0
            x, y = corner.co.x * size[0], corner.co.y * size[1]
            if upper:
                x, y = x * narrow[0] + shift[0], y * narrow[1] + shift[1]
            corner.co = (x, y, size[2] if upper else 0)
        bevel = self.edge(min(size), colour) if bevel is None else bevel
        self.add(part, colour, placed(at, turn), top, bevel)

    def drum(self, radius: float, height: float, at: Point, colour: str, *, top: str | None = None, sides: int = 12,
             upper: float | None = None, axis: str = "z", turn: float = 0, bevel: float = 0) -> None:
        """A round shape with flat sides. `upper` is its radius at the other end.

        Along "x" or "y" it lies down, and `at` is the middle of its length on its axis.
        """
        part = bmesh.new()
        end = radius if upper is None else upper
        bmesh.ops.create_cone(part, cap_ends=True, segments=sides, radius1=radius, radius2=end, depth=height)
        if end == 0:
            bmesh.ops.remove_doubles(part, verts=part.verts[:], dist=1e-5)
        spin = Matrix.Rotation(math.pi / sides, 4, "Z")
        if axis == "z":
            place = placed(at, turn) @ Matrix.Translation((0, 0, height / 2)) @ spin
        else:
            lie = Matrix.Rotation(math.pi / 2, 4, "Y") if axis == "x" else Matrix.Rotation(math.pi / 2, 4, "X")
            place = placed(at, turn) @ lie @ spin
        self.add(part, colour, place, top, bevel)

    def dome(self, radius: float, at: Point, colour: str, *, sides: int = 12, rings: int = 3, height: float | None = None) -> None:
        """Half a ball, or a flatter or taller cap when `height` is given."""
        rows = [(radius * math.cos(step * math.pi / 2 / rings), math.sin(step * math.pi / 2 / rings) * (height or radius))
                for step in range(rings)]
        self.lathe([*rows, (0, height or radius)], at, colour, sides=sides)

    def lathe(self, rows: list[tuple[float, float]], at: Point, colour: str | list[str], *, sides: int = 12) -> None:
        """Turns an outline of (radius, height) round its axis, from the bottom up.

        A list of colours gives one to each band.
        """
        bands = [colour] * (len(rows) - 1) if isinstance(colour, str) else colour
        for band, (low, high) in zip(bands, zip(rows, rows[1:]), strict=True):
            part = bmesh.new()
            ends = []
            for radius, z in (low, high):
                turns = [(step + 0.5) * 2 * math.pi / sides for step in range(sides)]
                ring = [(radius * math.cos(a), radius * math.sin(a), z) for a in turns] if radius else [(0, 0, z)] * sides
                ends.append([part.verts.new(point) for point in ring])
            for step in range(sides):
                after = (step + 1) % sides
                part.faces.new([ends[0][step], ends[0][after], ends[1][after], ends[1][step]])
            bmesh.ops.remove_doubles(part, verts=part.verts[:], dist=1e-6)
            self.add(part, band, placed(at, 0))

    def loft(self, levels: list[tuple[float, float, float, float, float]], colours: list[str], *, cut: float = 0.28) -> None:
        """A body through each level (z, x, y, width, depth), from the bottom up, with a colour between each two.

        `cut` takes that share off each corner, so 0.28 is nearly round.
        """
        part, rings = bmesh.new(), []
        # The layer comes first, because adding one forgets every face made so far.
        paint = part.faces.layers.int.new("paint")
        for z, x, y, width, depth in levels:
            w, d, c = width / 2, depth / 2, cut * min(width, depth)
            ring = [(w, c - d), (w, d - c), (w - c, d), (c - w, d), (-w, d - c), (-w, c - d), (c - w, -d), (w - c, -d)]
            rings.append([part.verts.new((x + across, y + along, z)) for across, along in ring])
        bands = [[part.faces.new([low[k], low[(k + 1) % 8], high[(k + 1) % 8], high[k]]) for k in range(8)]
                 for low, high in pairwise(rings)]
        bands[0].append(part.faces.new(rings[0][::-1]))
        bands[-1].append(part.faces.new(rings[-1]))
        for faces, colour in zip(bands, colours, strict=True):
            for face in faces:
                face[paint] = self.colours.index(colour) + 1
        self.add(part, colours[0], Matrix.Identity(4))

    def slab(self, outline: list[tuple[float, float]], length: float, at: Point, colour: str, *, top: str | None = None,
             along: str = "x", turn: float = 0, bevel: float | None = None) -> None:
        """A flat outline stretched along an axis, with `at` in the middle of its length.

        Along "x" the outline is (y, z), along "y" it is (x, z), and along "z" it is (x, y).
        """
        def point(a: float, b: float, c: float) -> Point:
            return {"x": (c, a, b), "y": (a, c, b), "z": (a, b, c)}[along]

        part = bmesh.new()
        near, far = (0, length) if along == "z" else (-length / 2, length / 2)
        ends = [[part.verts.new(point(a, b, c)) for a, b in outline] for c in (near, far)]
        part.faces.new(ends[0])
        part.faces.new(ends[1])
        for step in range(len(outline)):
            after = (step + 1) % len(outline)
            part.faces.new([ends[0][step], ends[0][after], ends[1][after], ends[1][step]])
        bmesh.ops.recalc_face_normals(part, faces=part.faces[:])
        if bevel is None:
            a, b = ([point[k] for point in outline] for k in (0, 1))
            bevel = self.edge(min(length, max(a) - min(a), max(b) - min(b)), colour)
        self.add(part, colour, placed(at, turn), top, bevel)

    def edge(self, thin: float, colour: str) -> float:
        """How far to cut the edges of a part, from its thinnest side. Small parts and lamps keep sharp edges."""
        return 0 if self.sharp or thin * self.grain < 0.25 or colour in GLOW else min(max(thin * 0.12, 0.03 / self.grain), 0.09)

    def tube(self, path: list[Point], radius: float, colour: str, *, sides: int = 6, caps: bool = False, bevel: float = 0) -> None:
        """A pipe through every point of a path, with a clean joint at each bend."""
        points = [Vector(point) for point in path]
        ways = [(b - a).normalized() for a, b in zip(points, points[1:])]
        side = ways[0].cross(Vector((0, 0, 1)))
        side = (side if side.length > 0.01 else Vector((1, 0, 0))).normalized()
        across = [side * math.cos(a) + ways[0].cross(side) * math.sin(a)
                  for a in ((step + 0.5) * 2 * math.pi / sides for step in range(sides))]
        part = bmesh.new()
        rings = []
        for place, point in enumerate(points):
            before, after = ways[max(place - 1, 0)], ways[min(place, len(ways) - 1)]
            flat = (before + after).normalized()
            # Slide each line of the pipe along its own direction until it meets the joint.
            spots = [spoke * radius - before * ((spoke * radius).dot(flat) / before.dot(flat)) for spoke in across]
            rings.append([part.verts.new(point + spot) for spot in spots])
            turn = before.rotation_difference(after)
            across = [turn @ spoke for spoke in across]
        for low, high in zip(rings, rings[1:]):
            for step in range(sides):
                after = (step + 1) % sides
                part.faces.new([low[step], low[after], high[after], high[step]])
        if caps:
            part.faces.new(rings[0])
            part.faces.new(rings[-1])
        bmesh.ops.recalc_face_normals(part, faces=part.faces[:])
        self.add(part, colour, Matrix.Identity(4), bevel=bevel)

    def bolts(self, count: int, radius: float, z: float, size: float = 0.13, *, at: tuple[float, float] = (0, 0),
              colour: str = "HULL", start: float = 0) -> None:
        """A ring of bolt heads."""
        for step in range(count):
            a = math.radians(start) + step * 2 * math.pi / count
            self.drum(size, size * 0.7, (at[0] + radius * math.cos(a), at[1] + radius * math.sin(a), z), colour, sides=6, upper=size * 0.8)

    def armour(self, width: float, front: tuple[float, float], back: tuple[float, float], at: tuple[float, float], *, thick: float = 0.3,
               ribs: int = 3, panel: tuple[float, float, float, float] | None = None) -> None:
        """A steep roof plate that sheds falling metal, from its low `front` (y, z) to its high `back`.

        It has thick ribs, a pale edge that shows its outline from far away, and one painted `panel`: how far across and
        up its middle is, from 0 to 1, and its width and length.
        """
        x, y = at
        low, high = Vector((0, *front)), Vector((0, *back))
        up = (high - low).normalized()
        out = Vector((0, -up.z, up.y))

        def plate(across: float, wide: float, start: float, end: float, bottom: float, top: float, colour: str, bevel: float | None = None) -> None:
            corners = [low + (high - low) * share + out * lift for share, lift in ((start, bottom), (end, bottom), (end, top), (start, top))]
            self.slab([(corner.y, corner.z) for corner in corners], wide, (x + across, y, 0), colour, bevel=bevel)

        plate(0, width, 0, 1, 0, thick, "HULL")
        self.scraped = True
        for side in (-1, 1):
            plate(side * (width / 2 - 0.08), 0.18, -0.01, 1.01, -0.03, thick + 0.12, "HULL", 0)
        # On a wide roof a bare front edge would be one long, nearly white line, and those are for crews and puffs of heat.
        self.scraped = width < 5
        plate(0, width - 0.3, -0.02, 0.05, -0.03, thick + 0.12, "HULL", 0)
        self.scraped = False
        for rib in range(ribs):
            across = (rib / (ribs - 1) - 0.5) * width * 0.72 if ribs > 1 else 0
            plate(across, 0.3, 0.04, 0.96, thick - 0.05, thick + 0.24, "HULL_DARK", 0.06)
        if panel:
            across, share, wide, long = panel
            half = long / 2 / (high - low).length
            plate((across - 0.5) * width, wide, share - half, share + half, thick - 0.05, thick + 0.09, "PAINT", 0.04)

    def ribs(self, rows: list[tuple[float, float]], at: Point, count: int, thick: float = 0.2, *, start: float | None = None,
             colour: str = "HULL_DARK") -> None:
        """Ribs up the outside of a round body, along its outline of (radius, height). They cover its corners when `count` is its sides."""
        for step in range(count):
            a = math.radians(180 / count if start is None else start) + step * 2 * math.pi / count
            self.tube([(at[0] + r * math.cos(a), at[1] + r * math.sin(a), at[2] + z) for r, z in rows], thick, colour, sides=4)

    def leaning(self, size: Point, at: Point, *, lean: float = 0.86, ribs: tuple[int, int] = (0, 2), colour: str = "HULL", turn: float = 0) -> None:
        """A block whose walls lean in, with thick ribs: `ribs` counts those on the front and back, and on each side."""
        wide, deep, high = size
        self.box(size, at, colour, narrow=(lean, lean), bevel=0.16, turn=turn)
        c, d = math.cos(math.radians(turn)), math.sin(math.radians(turn))
        for around, count, long, away in ((0, ribs[0], wide, deep), (180, ribs[0], wide, deep), (90, ribs[1], deep, wide), (-90, ribs[1], deep, wide)):
            for step in range(count):
                along = (step / (count - 1) - 0.5) * (long * 0.8) if count > 1 else 0
                way = math.radians(around)
                x, y = math.cos(way) * along + math.sin(way) * away / 2, math.sin(way) * along - math.cos(way) * away / 2
                self.buttress((at[0] + c * x - d * y, at[1] + d * x + c * y, at[2]), turn + around, high + 0.06,
                              deep=0.22, lean=away * (1 - lean) / 2, wide=0.36)

    def buttress(self, at: Point, turn: float, height: float, *, deep: float = 0.75, lean: float = 0.3, wide: float = 0.38,
                 colour: str = "HULL_DARK") -> None:
        """A thick rib against a wall that slopes in. It stands on `at` and leans `lean` towards the back of its `turn`."""
        self.slab([(-deep, 0), (0.25, 0), (0.25 + lean, height), (lean - deep * 0.25, height), (-deep, height * 0.25)], wide, at, colour, turn=turn, bevel=0.07)

    def base(self, width: float, depth: float, *, height: float = 0.3, cut: float = 0.8, colour: str = "HULL_DARK",
             top: str | None = None) -> None:
        """The floor a building stands on, with cut corners. It reaches below the ground."""
        w, d = width / 2, depth / 2
        outline = [(w - cut, -d), (w, cut - d), (w, d - cut), (w - cut, d), (cut - w, d), (-w, d - cut), (-w, cut - d), (cut - w, -d)]
        self.slab(outline if cut else [(w, -d), (w, d), (-w, d), (-w, -d)], height + FOOTING, (0, 0, -FOOTING), colour, along="z", top=top)

    def round_base(self, radius: float, *, height: float = 0.3, sides: int = 16, colour: str = "HULL_DARK", top: str | None = None) -> None:
        self.drum(radius, height + FOOTING, (0, 0, -FOOTING), colour, sides=sides, top=top)

    def break_off(self, at: Point, way: Point, inside: str = "ASH_DARK") -> None:
        """Cuts the model along a flat plane through `at`, and throws away the side that `way` points to.

        The cut shows the colour `inside`. Add rubble afterwards. Use it for a broken building.
        """
        everything = self.whole.verts[:] + self.whole.edges[:] + self.whole.faces[:]
        cut = bmesh.ops.bisect_plane(self.whole, geom=everything, plane_co=at, plane_no=way, clear_outer=True)
        edges = [thing for thing in cut["geom_cut"] if isinstance(thing, bmesh.types.BMEdge)]
        filled = bmesh.ops.holes_fill(self.whole, edges=edges, sides=0)
        for face in filled["faces"]:
            face.material_index = self.colours.index(inside)
            face.normal_update()
            if face.normal.dot(Vector(way)) < 0:
                face.normal_flip()
            face[self.whole.faces.layers.int["kind"]] = SURFACE.get(inside, 0)
            # Blender copies this from a neighbour, which may be a bright, worn edge.
            face[self.whole.faces.layers.int["worn"]] = 0
            lay(face, self.whole.loops.layers.uv["surface"])

    def rubble(self, pieces: list[tuple[float, float, float]], colour: str, *, z: float = 0) -> None:
        """Tilted lumps of 10 triangles each, one for each (x, y, size)."""
        for number, (x, y, size) in enumerate(pieces):
            shift = (size * 0.2, -size * 0.1)
            self.box((size, size * 0.7, size * 0.55), (x, y, z), colour, narrow=(0.6, 0.7), shift=shift, turn=number * 67 + 20)

    def save(self) -> int:
        """Writes the .glb file and returns how many triangles it has."""
        # The camera always looks down, so nobody sees a face that points at the ground.
        hidden = [face for face in self.whole.faces if face.normal.z < -0.96]
        bmesh.ops.delete(self.whole, geom=hidden, context="FACES")
        # Bands of one round shape share their corners, so that light runs over them smoothly.
        bmesh.ops.remove_doubles(self.whole, verts=self.whole.verts[:], dist=1e-4)
        # Shading is stored at the corners of faces, so long faces need a few more.
        for _ in range(3):
            long = [edge for edge in self.whole.edges if edge.calc_length() > self.longest / self.grain]
            if not long:
                break
            bmesh.ops.subdivide_edges(self.whole, edges=long, cuts=1, use_grid_fill=False)
        bmesh.ops.triangulate(self.whole, faces=self.whole.faces[:])
        self.whole.normal_update()
        faces = [face for face in self.whole.faces if face.calc_area() > 1e-6]
        if len(faces) > self.most_triangles:
            raise ValueError(f"{self.name} has {len(faces)} triangles, over its limit of {self.most_triangles}")
        corners = np.array([[(v.co.x, v.co.z, -v.co.y) for v in face.verts] for face in faces])
        # Tiny differences between computers must not change the file.
        corners = corners.round(4) + 0.0
        names = [self.colours[face.material_index] for face in faces]
        part = {
            "POSITION": corners.reshape(-1, 3).astype("<f4"),
            **self.surfaces(faces, names),
            "TEXCOORD_0": places_in(read_palette(), names, GLOW).repeat(3, axis=0),
        }
        out = Writer()
        mesh = {"name": self.name, "primitives": [out.add_part(part)]}
        scene = {"scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": self.name, "mesh": 0}], "meshes": [mesh]}
        target = ART / self.folder / f"{self.name}.glb"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(out.pack(scene))
        low, high = corners.reshape(-1, 3).min(0), corners.reshape(-1, 3).max(0)
        size = f"{high[0] - low[0]:.1f} x {high[2] - low[2]:.1f} m, {high[1]:.1f} m tall"
        print(f"{self.folder}/{self.name}: {len(faces)} triangles, {size}")
        return len(faces)

    def surfaces(self, faces: list[bmesh.types.BMFace], names: list[str]) -> dict[str, np.ndarray]:
        """What the shared material needs at each corner of each face.

        NORMAL rounds off bevels and drums. TEXCOORD_1 is the place on the surface, in tiles of 4 metres, and TANGENT is
        its direction. COLOR_0 holds the light that reaches a corner, whether an edge is worn, the layer, and how much soot lets through.
        """
        worn, kind, spots = self.whole.faces.layers.int["worn"], self.whole.faces.layers.int["kind"], self.whole.loops.layers.uv["surface"]
        tree = BVHTree.FromBMesh(self.whole, epsilon=0)
        normals, tangents, places, colours, known = [], [], [], [], {}
        for face, name in zip(faces, names, strict=True):
            layer = PLAIN if name in GLOW or name in WITH_MEANING else face[kind]
            a, b, c = face.loops
            one, two = (Vector(other[spots].uv) - Vector(a[spots].uv) for other in (b, c))
            size = one.x * two.y - two.x * one.y
            along = ((b.vert.co - a.vert.co) * two.y - (c.vert.co - a.vert.co) * one.y) * (1 if size >= 0 else -1)
            for loop in face.loops:
                normal = Vector((0, 0, 0))
                for near in loop.vert.link_faces:
                    if near is face or near.normal.angle(face.normal, 9) < self.soft:
                        # Large faces win, so that they stay flat and the bevel between them bends.
                        normal += near.normal * near.calc_area() * (0.02 if near[worn] else 1)
                normal = normal.normalized() if normal.length > 1e-9 else face.normal
                key = tuple(round(value, 3) for value in (*loop.vert.co, *normal))
                if key not in known:
                    known[key] = daylight(tree, loop.vert.co, normal, 3 / self.grain, self.least_light)
                flat = (along - normal * along.dot(normal)).normalized() if along.length > 1e-9 else normal.orthogonal()
                normals.append((normal.x, normal.z, -normal.y))
                tangents.append((flat.x, flat.z, -flat.y, 1 if size >= 0 else -1))
                places.append((loop[spots].uv.x / 4 * self.grain, -loop[spots].uv.y / 4 * self.grain))
                soot = 1.0
                if self.sooty and name in SOOT:
                    soot = SOOT[name] * (DIRTY + (1 - DIRTY) * min(max(loop.vert.co.z / CLEAN, 0), 1))
                colours.append((known[key], float(face[worn]), layer / 5, soot))
        found = {"NORMAL": normals, "TANGENT": tangents, "TEXCOORD_1": places, "COLOR_0": colours}
        return {name: (np.array(values).round(3) + 0.0).astype("<f4") for name, values in found.items()}

    def to_scene(self) -> None:
        """Puts the model in the open Blender file, with a material for each colour."""
        mesh = bpy.data.meshes.new(self.name)
        self.whole.to_mesh(mesh)
        palette = read_palette()
        for name in self.colours:
            material = bpy.data.materials.get(name) or bpy.data.materials.new(name)
            shown = palette[name]
            linear = np.where(shown <= 0.04045, shown / 12.92, ((shown + 0.055) / 1.055) ** 2.4)
            material.diffuse_color = (*linear, 1)
            material.use_nodes = True
            shader = next(node for node in material.node_tree.nodes if node.type == "BSDF_PRINCIPLED")
            shader.inputs["Base Color"].default_value = (*linear, 1)
            if name in GLOW:
                shader.inputs["Emission Color"].default_value = (*linear, 1)
                shader.inputs["Emission Strength"].default_value = 1
            mesh.materials.append(material)
        bpy.context.scene.collection.objects.link(bpy.data.objects.new(self.name, mesh))


def placed(at: Point, turn: float) -> Matrix:
    return Matrix.Translation(at) @ Matrix.Rotation(math.radians(turn), 4, "Z")


def cover(part: bmesh.types.BMesh) -> None:
    """Lays the surface over every face, in metres: level lines stay level, and joints line up from one part to the next."""
    spots = part.loops.layers.uv.get("surface")
    if spots:
        return
    spots = part.loops.layers.uv.new("surface")
    for face in part.faces:
        lay(face, spots)


def lay(face: bmesh.types.BMFace, spots: bmesh.types.BMLayerItem) -> None:
    across = Vector((0, 0, 1)).cross(face.normal)
    across = across.normalized() if across.length > 0.1 else Vector((1, 0, 0))
    up = face.normal.cross(across)
    for loop in face.loops:
        loop[spots].uv = (loop.vert.co.dot(across), loop.vert.co.dot(up))


# Directions spread evenly over half a ball, most of them near the top.
RAYS = [(math.sqrt((n + 0.5) / 64), n * math.pi * (3 - math.sqrt(5))) for n in range(64)]


def daylight(tree: BVHTree, spot: Vector, normal: Vector, reach: float, least: float) -> float:
    """How much of the sky a point sees, from 0 to 1. The ground and the model itself hide the rest."""
    if spot.z < -0.01:
        return 0.6
    side = normal.orthogonal().normalized()
    other = normal.cross(side)
    start, seen = spot + normal * reach / 75, 0.0
    for out, turn in RAYS:
        way = side * out * math.cos(turn) + other * out * math.sin(turn) + normal * math.sqrt(1 - out * out)
        far = tree.ray_cast(start, way, reach)[3]
        if way.z < 0:
            far = min(far if far is not None else reach, max(start.z, 0) / -way.z)
        seen += 1 if far is None else min(far / reach, 1) ** 0.6
    return least + (1 - least) * seen / len(RAYS)
