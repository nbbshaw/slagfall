"""The shapes that every Blender model in this folder is built from.

Blender runs as a Python module, so no window is needed: pip install bpy numpy pillow.
Work in Blender's directions: 1 unit is 1 metre, Z is up, the front faces -Y, and the
ground is at 0. save() turns that into the game's directions, where the front faces +Z.

Every shape takes the name of a colour in game/art/palette.gd. LAMP gives off light.
A shape stands on `at`, the middle of its underside, unless it says otherwise.
"""

import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from repaint import ART, Writer, places_in, read_palette  # noqa: E402

GLOW = ["LAMP"]
# These colours mean something in the game. A model needs a reason to use one.
WITH_MEANING = {"SLAG_CORE", "SLAG", "SLAG_DULL", "DANGER", "SHIELD", "MACHINE"}
# How far a building reaches below the ground, so that no gap shows on a slope.
FOOTING = 3.0
Point = tuple[float, float, float]


class Model:
    """One model, drawn in one call. `meaning` lists the colours with a meaning it may use."""

    def __init__(self, name: str, folder: str, most_triangles: int, meaning: tuple[str, ...] = ()) -> None:
        self.name, self.folder, self.most_triangles = name, folder, most_triangles
        self.meaning = set(meaning)
        self.colours = list(read_palette())
        self.whole = bmesh.new()

    def add(self, part: bmesh.types.BMesh, colour: str, place: Matrix, top: str | None = None, bevel: float = 0) -> None:
        """Puts a finished part in its place. `top` is another colour for faces that point up."""
        for name in (colour, top or colour):
            if name in WITH_MEANING - self.meaning:
                raise ValueError(f"{self.name} may not use {name}, because it has a meaning")
        if bevel:
            edges = [edge for edge in part.edges if edge.calc_face_angle(0) > 0.5]
            bmesh.ops.bevel(part, geom=edges, offset=bevel, segments=1, affect="EDGES", clamp_overlap=True)
        part.transform(place)
        if place.determinant() < 0:
            bmesh.ops.reverse_faces(part, faces=part.faces[:])
        part.normal_update()
        for face in part.faces:
            face.material_index = self.colours.index(top if top and face.normal.z > 0.7 else colour)
        mesh = bpy.data.meshes.new("part")
        part.to_mesh(mesh)
        part.free()
        self.whole.from_mesh(mesh)
        bpy.data.meshes.remove(mesh)

    def box(self, size: Point, at: Point, colour: str, *, top: str | None = None, bevel: float = 0,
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
        self.add(part, colour, placed(at, turn), top, bevel)

    def drum(self, radius: float, height: float, at: Point, colour: str, *, top: str | None = None, sides: int = 12,
             upper: float | None = None, axis: str = "z", turn: float = 0) -> None:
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
        self.add(part, colour, place, top)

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

    def slab(self, outline: list[tuple[float, float]], length: float, at: Point, colour: str, *, top: str | None = None,
             along: str = "x", turn: float = 0, bevel: float = 0) -> None:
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
        self.add(part, colour, placed(at, turn), top, bevel)

    def tube(self, path: list[Point], radius: float, colour: str, *, sides: int = 6, caps: bool = False) -> None:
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
        self.add(part, colour, Matrix.Identity(4))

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
        bmesh.ops.triangulate(self.whole, faces=self.whole.faces[:])
        faces = [face for face in self.whole.faces if face.calc_area() > 1e-6]
        if len(faces) > self.most_triangles:
            raise ValueError(f"{self.name} has {len(faces)} triangles, over its limit of {self.most_triangles}")
        corners = np.array([[(v.co.x, v.co.z, -v.co.y) for v in face.verts] for face in faces])
        # Tiny differences between computers must not change the file.
        corners = corners.round(4) + 0.0
        normals = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
        normals = (normals / np.linalg.norm(normals, axis=1, keepdims=True)).round(4) + 0.0
        names = [self.colours[face.material_index] for face in faces]
        part = {
            "POSITION": corners.reshape(-1, 3).astype("<f4"),
            "NORMAL": normals.repeat(3, axis=0).astype("<f4"),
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
