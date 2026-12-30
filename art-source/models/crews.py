"""The people of a crew. The game draws them over three times larger than life, so their surface is finer."""

import math

import bmesh
from kit import CLOTH, Model
from mathutils import Matrix


def ball(m: Model, at: tuple[float, float, float], size: tuple[float, float, float], colour: str,
         around: tuple[float, float] = (0, 360), height: tuple[float, float] = (-90, 90), steps: tuple[int, int] = (14, 6)) -> None:
    """Part of a ball. `around` counts in degrees from the front, and `height` from the middle up."""
    part = bmesh.new()
    rows = []
    for row in range(steps[1] + 1):
        up = math.radians(height[0] + (height[1] - height[0]) * row / steps[1])
        turns = [math.radians(around[0] + (around[1] - around[0]) * step / steps[0]) for step in range(steps[0] + 1)]
        rows.append([part.verts.new((size[0] * math.cos(up) * math.sin(a), -size[1] * math.cos(up) * math.cos(a), size[2] * math.sin(up)))
                     for a in turns])
    for low, high in zip(rows, rows[1:]):
        for step in range(steps[0]):
            part.faces.new([low[step], low[step + 1], high[step + 1], high[step]])
    bmesh.ops.remove_doubles(part, verts=part.verts[:], dist=1e-5)
    m.add(part, colour, Matrix.Translation(at))


def crew(down: bool = False) -> Model:
    """One of the crew: a padded suit, a large helmet with a lit visor, and an air pack with a work light.

    `down` is the same figure flat on its back with its limbs spread, so that its outline alone says so.
    """
    m = Model("crew_down" if down else "crew", "crews", 1000, grain=3.3)
    for side in (-1, 1):
        foot = (0.42 if down else 0.17) * side
        hip = 0.16 * side
        knee = (foot + hip) / 2
        # A boot with a thick sole and a toe.
        m.box((0.27, 0.44, 0.06), (foot, -0.06, 0), "ASH_DARK", bevel=0)
        m.loft([(0.06, foot, -0.06, 0.25, 0.41), (0.12, foot, -0.05, 0.25, 0.38), (0.19, foot, 0, 0.23, 0.26)],
               ["HULL_DARK"] * 2)
        m.surface = CLOTH
        m.loft([(0.17, foot, 0, 0.24, 0.27), (0.3, foot, 0, 0.25, 0.28), (0.44, knee, 0, 0.22, 0.25), (0.62, hip, 0, 0.27, 0.31)], ["HULL_LIGHT"] * 3)
        m.surface = None
        m.box((0.15, 0.06, 0.13), (knee, -0.12, 0.38), "HULL_LIGHT", narrow=(0.7, 0.9), bevel=0)
        if down:
            # Flung out and up, away from the body.
            arm = [(0.98, 0.32), (1.18, 0.55), (1.4, 0.8), (1.52, 0.9), (1.62, 0.97)]
        else:
            arm = [(1.1, 0.36), (0.9, 0.43), (0.7, 0.49), (0.62, 0.51), (0.48, 0.53)]
        path = [(x * side, -0.03 * step / 2, z) for step, (z, x) in enumerate(arm)]
        m.tube(path[:2], 0.135, "RUST", sides=7)
        m.surface = CLOTH
        m.tube(path[1:3], 0.125, "HULL_LIGHT", sides=7)
        m.surface = None
        m.tube(path[2:4], 0.145, "HULL", sides=7, caps=True)
        m.tube(path[3:], 0.115, "HULL_DARK", sides=6, caps=True)
        ball(m, path[0], (0.18, 0.19, 0.17), "RUST", steps=(6, 2), height=(-20, 90))
    m.surface = CLOTH
    m.loft([(0.54, 0, 0, 0.44, 0.3), (0.62, 0, 0, 0.56, 0.38), (0.78, 0, 0, 0.55, 0.37)], ["HULL_LIGHT"] * 2)
    m.surface = None
    m.loft([(0.78, 0, 0, 0.58, 0.4), (0.83, 0, 0, 0.58, 0.4)], ["HULL"])
    m.loft([(0.84, 0, 0, 0.56, 0.38), (0.94, 0, 0, 0.62, 0.42), (1.1, 0, 0, 0.62, 0.42), (1.2, 0, 0, 0.42, 0.34)], ["RUST"] * 3)
    for x in (-0.19, 0.19):
        m.box((0.13, 0.08, 0.13), (x, -0.2, 0.66), "HULL_LIGHT", bevel=0)
    # The controls on the chest.
    m.box((0.2, 0.07, 0.13), (0, -0.21, 0.92), "HULL_DARK", bevel=0.025)
    m.drum(0.35, 0.09, (0, 0, 1.14), "HULL_DARK", sides=14, upper=0.32)
    # The helmet is large, because the camera looks down on it.
    head = (0, -0.01, 1.48)
    ball(m, head, (0.335, 0.33, 0.33), "HULL_LIGHT", height=(-62, 90), steps=(13, 6))
    ball(m, head, (0.348, 0.348, 0.35), "HULL_DARK", around=(-66, 66), height=(-44, 30), steps=(6, 2))
    ball(m, head, (0.362, 0.366, 0.36), "LAMP", around=(-55, 55), height=(-35, 20), steps=(6, 2))
    for side in (-1, 1):
        m.drum(0.09, 0.1, (side * 0.335, 0.02, 1.45), "RUST", axis="x", sides=6)
    if not down:
        # The air pack: a frame, two bottles, and a light on top that shows from above and behind.
        m.box((0.4, 0.2, 0.56), (0, 0.29, 0.62), "HULL", bevel=0.045)
        for side in (-1, 1):
            m.lathe([(0.095, 0.6), (0.095, 1.08), (0.05, 1.17), (0, 1.18)], (side * 0.2, 0.37, 0), "HULL_DARK", sides=6)
            m.tube([(side * 0.2, 0.36, 1.1), (side * 0.3, 0.3, 1.24), (side * 0.27, 0.1, 1.2)], 0.03, "ASH_DARK", sides=4)
        m.box((0.24, 0.12, 0.1), (0, 0.36, 1.16), "LAMP")
    if down:
        bmesh.ops.transform(m.whole, matrix=Matrix.Rotation(-math.pi / 2, 4, "X"), verts=m.whole.verts[:])
        low = min(corner.co.z for corner in m.whole.verts)
        ys = [corner.co.y for corner in m.whole.verts]
        bmesh.ops.translate(m.whole, vec=(0, -(min(ys) + max(ys)) / 2, -low), verts=m.whole.verts[:])
    return m


def crew_down() -> Model:
    return crew(down=True)


MODELS = [crew, crew_down]
