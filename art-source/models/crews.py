"""The people of a crew. Their surface is finer than that of the buildings."""

import math
from collections.abc import Callable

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


def rolls(m: Model) -> None:
    """The padded suit: thick rolls round the body and the legs, wider than anything else on a crew."""
    m.surface = CLOTH
    for low, high, wide, colour in ((0.52, 0.78, 0.92, "HULL_LIGHT"), (0.78, 1.0, 1.0, "PAINT"), (1.0, 1.2, 0.86, "HULL_LIGHT")):
        middle = (low + high) / 2
        m.loft([(low, 0, 0, wide - 0.16, wide * 0.7 - 0.12), (middle, 0, 0, wide, wide * 0.72), (high, 0, 0, wide - 0.16, wide * 0.7 - 0.12)], [colour] * 2)
    m.surface = None


def plates(m: Model, down: bool) -> None:
    """The plated suit: a breastplate that slopes in, shoulder plates wider than the helmet, and shin plates."""
    m.slab([(-0.4, 0.84), (-0.36, 0.62), (0.2, 0.62), (0.2, 1.16), (-0.3, 1.16)], 0.62, (0, 0, 0), "HULL", bevel=0.05)
    m.box((0.2, 0.04, 0.2), (0.14, -0.39, 0.76), "PAINT", bevel=0)
    for side in (-1, 1):
        high = 1.22 if down else 1.12
        m.slab([(side * 0.32, high + 0.2), (side * 0.32, high + 0.08), (side * 0.86, high - 0.24), (side * 0.9, high - 0.14), (side * 0.6, high + 0.16)], 0.66,
               (0, 0, 0), "HULL", along="y", bevel=0.04)
        foot = (0.42 if down else 0.19) * side
        m.slab([(-0.34, 0.06), (-0.1, 0.06), (-0.1, 0.52), (-0.24, 0.52)], 0.34, (foot, 0, 0), "HULL", bevel=0)


LIFT = 0.45


def frame(m: Model, down: bool) -> None:
    """The runner's frame: a long, springy leg outside each of the crew's own, from the hip back to a knee and down to a blade."""
    for side in (-1, 1):
        far = (0.66 if down else 0.45) * side
        m.slab([(-0.55, 0), (-0.02, 0.0), (0.12, 0.16), (-0.12, 0.13), (-0.5, 0.07)], 0.17, (far, 0, 0), "HULL_DARK", bevel=0)
        m.tube([(far, -0.02, 0.1), (far, 0.36, 0.66)], 0.08, "HULL", sides=4)
        m.box((0.24, 0.26, 0.24), (far, 0.34, 0.56), "PAINT", bevel=0)
        m.tube([(far, 0.34, 0.7), (0.36 * side, 0.0, 1.22)], 0.095, "HULL", sides=4)
        m.box((0.2, 0.3, 0.22), (0.36 * side, 0, 1.12), "HULL_DARK", bevel=0)


def cutter(m: Model, down: bool) -> None:
    """The hot cutter: a thick lance held out in front with a two-horned head, and a tank across the back.

    A bright bar burns between the horns. When a crew is down, the lance and the tank lie beside it, and the bar is out.
    """
    if down:
        m.tube([(0.85, 0.2, 1.0), (0.85, 0.2, 0.0)], 0.085, "HULL_DARK", sides=4, caps=True)
        m.box((0.24, 0.24, 0.4), (0.85, 0.2, 0.3), "PAINT", bevel=0)
        m.box((0.95, 0.2, 0.2), (0.85, 0.2, -0.15), "HULL", bevel=0)
        for side in (-1, 1):
            m.box((0.2, 0.2, 0.5), (0.85 + side * 0.42, 0.2, -0.6), "HULL", bevel=0)
        m.drum(0.22, 0.85, (-0.85, 0.12, 0.1), "PAINT", sides=8)
        return
    m.tube([(0.12, -0.2, 0.94), (0, -1.1, 0.56)], 0.085, "HULL_DARK", sides=4, caps=True)
    m.slab([(-1.12, 0.42), (-0.72, 0.6), (-0.72, 0.84), (-1.12, 0.68)], 0.24, (0, 0, 0), "PAINT", bevel=0)
    m.box((0.95, 0.24, 0.24), (0, -1.16, 0.4), "HULL", bevel=0)
    for side in (-1, 1):
        m.slab([(-1.72, 0.2), (-1.05, 0.38), (-1.05, 0.64), (-1.72, 0.34)], 0.2, (side * 0.45, 0, 0), "HULL", bevel=0)
    m.box((0.72, 0.1, 0.1), (0, -1.5, 0.34), "LAMP")
    m.drum(0.25, 1.0, (0, 0.44, 0.92), "PAINT", axis="x", sides=8)
    m.tube([(0.3, 0.4, 0.8), (0.36, 0, 0.72), (0.08, -0.5, 0.8)], 0.035, "ASH_DARK", sides=3)


def crew(down: bool = False, suit: str = "") -> Model:
    """One of the crew: a padded suit, a large helmet with a lit visor, and an air pack with a work light.

    `down` is the same figure flat on its back with its limbs spread, so that its outline alone says so.
    A better `suit` changes the outline, but never the helmet. Under it, small parts that it hides are left out.
    """
    m = Model("crew" + (f"_{suit}" if suit else "") + ("_down" if down else ""), "crews", 1000, grain=3.3)
    # People keep their suits clean, and must stay the palest thing in the game.
    m.sooty = False
    padded, plated, cutting = suit == "padded_suit", suit == "plated_suit", suit == "hot_cutter"
    out = 0.2 if padded else 0.06 if plated else 0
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
        if not suit:
            m.box((0.15, 0.06, 0.13), (knee, -0.12, 0.38), "HULL_LIGHT", narrow=(0.7, 0.9), bevel=0)
        if down:
            # Flung out and up, away from the body.
            arm = [(0.98, 0.32), (1.18, 0.55), (1.4, 0.8), (1.52, 0.9), (1.62, 0.97)]
        else:
            arm = [(1.1, 0.36), (0.9, 0.43), (0.7, 0.49), (0.62, 0.51), (0.48, 0.53)]
        path = [((x + out) * side, -0.03 * step / 2, z) for step, (z, x) in enumerate(arm)]
        if cutting and not down:
            # Both hands on the pole, one ahead of the other.
            hand = (0.06, -0.62, 0.76) if side == 1 else (0.0, -0.86, 0.68)
            elbow = (0.42 * side, -0.24, 0.84)
            near, close = (tuple(e + (h - e) * part for e, h in zip(elbow, hand)) for part in (0.5, 0.72))
            path = [path[0], elbow, near, close, hand]
        m.tube(path[:2], 0.135, "PAINT", sides=7)
        m.surface = CLOTH
        m.tube(path[1:3], 0.125, "HULL_LIGHT", sides=7)
        m.surface = None
        m.tube(path[2:4], 0.145, "HULL", sides=7, caps=True)
        m.tube(path[3:], 0.115, "HULL_DARK", sides=6, caps=True)
        if padded:
            m.surface = CLOTH
            m.loft([(0.18, foot, 0, 0.3, 0.32), (0.36, foot, 0, 0.42, 0.46), (0.54, hip, 0, 0.34, 0.36)], ["HULL_LIGHT"] * 2)
            m.surface = None
        if not plated:
            ball(m, path[0], (0.18, 0.19, 0.17), "PAINT", steps=(6, 2), height=(-20, 90))
    if padded:
        rolls(m)
    else:
        m.surface = CLOTH
        m.loft([(0.54, 0, 0, 0.44, 0.3), (0.62, 0, 0, 0.56, 0.38), (0.78, 0, 0, 0.55, 0.37)], ["HULL_LIGHT"] * 2)
        m.surface = None
        m.loft([(0.78, 0, 0, 0.58, 0.4), (0.83, 0, 0, 0.58, 0.4)], ["HULL"])
        m.loft([(0.84, 0, 0, 0.56, 0.38), (0.94, 0, 0, 0.62, 0.42), (1.1, 0, 0, 0.62, 0.42), (1.2, 0, 0, 0.42, 0.34)], ["PAINT"] * 3)
        for x in () if suit else (-0.19, 0.19):
            m.box((0.13, 0.08, 0.13), (x, -0.2, 0.66), "HULL_LIGHT", bevel=0)
        # The controls on the chest.
        if not plated:
            m.box((0.2, 0.07, 0.13), (0, -0.21, 0.92), "HULL_DARK", bevel=0.025)
    if plated:
        plates(m, down)
    m.drum(0.35, 0.09, (0, 0, 1.14), "HULL_DARK", sides=14, upper=0.32)
    # The helmet is large, because the camera looks down on it.
    head = (0, -0.01, 1.48)
    ball(m, head, (0.335, 0.33, 0.33), "HULL_LIGHT", height=(-62, 90), steps=(13, 6))
    ball(m, head, (0.348, 0.348, 0.35), "HULL_DARK", around=(-66, 66), height=(-44, 30), steps=(6, 2))
    ball(m, head, (0.362, 0.366, 0.36), "LAMP", around=(-55, 55), height=(-35, 20), steps=(6, 2))
    for side in (-1, 1):
        m.drum(0.09, 0.1, (side * 0.335, 0.02, 1.45), "PAINT", axis="x", sides=6)
    if cutting:
        cutter(m, down)
    elif not down:
        # The air pack: a frame, two bottles, and a light on top that shows from above and behind.
        m.box((0.4, 0.2, 0.56), (0, 0.29, 0.62), "HULL", bevel=0 if suit else 0.045)
        for side in (-1, 1):
            m.lathe([(0.095, 0.6), (0.095, 1.08), (0.05, 1.17), (0, 1.18)], (side * 0.2, 0.37, 0), "HULL_DARK", sides=6)
            if not suit:
                m.tube([(side * 0.2, 0.36, 1.1), (side * 0.3, 0.3, 1.24), (side * 0.27, 0.1, 1.2)], 0.03, "ASH_DARK", sides=4)
        m.box((0.24, 0.12, 0.1), (0, 0.36, 1.16), "LAMP")
    if suit == "runner_frame":
        bmesh.ops.translate(m.whole, vec=(0, 0, LIFT), verts=m.whole.verts[:])
        frame(m, down)
    if down:
        bmesh.ops.transform(m.whole, matrix=Matrix.Rotation(-math.pi / 2, 4, "X"), verts=m.whole.verts[:])
        low = min(corner.co.z for corner in m.whole.verts)
        ys = [corner.co.y for corner in m.whole.verts]
        bmesh.ops.translate(m.whole, vec=(0, -(min(ys) + max(ys)) / 2, -low), verts=m.whole.verts[:])
    return m


def soldier(down: bool = False) -> Model:
    """One of a squad of three. Darker than a crew, with square shoulders, a shield plate on the left arm and a long gun.

    On the ground a slag wall hides all of it. To show from the waist up, the game has to lift it behind the wall. `down` lies on its back like a crew, with both beside it.
    """
    m = Model("soldier" + ("_down" if down else ""), "crews", 1000, grain=3.3)
    m.sooty = False
    for side in (-1, 1):
        foot = (0.42 if down else 0.22) * side
        m.box((0.3, 0.48, 0.16), (foot, -0.06, 0), "ASH_DARK", bevel=0)
        m.surface = CLOTH
        m.loft([(0.16, foot, 0, 0.25, 0.28), (0.4, foot, 0, 0.25, 0.28), (0.64, 0.17 * side, 0, 0.3, 0.33)], ["HULL_DARK"] * 2)
        m.surface = None
        m.slab([(-0.24, 0.2), (-0.1, 0.16), (-0.1, 0.5), (-0.2, 0.54)], 0.24, (foot, 0, 0), "HULL", bevel=0)
        # Straight, square shoulder plates, where a crew has round ones.
        m.box((0.36, 0.56, 0.24), (side * 0.52, 0, 1.04), "PAINT", bevel=0.05)
        if down:
            path = [(side * 0.52, 0, 1.05), (side * 0.78, 0, 1.2), (side * 0.95, 0, 1.5)]
        elif side == 1:
            path = [(0.52, 0, 1.05), (0.56, -0.12, 0.82), (0.34, -0.5, 0.88)]
        else:
            path = [(-0.52, 0, 1.05), (-0.58, -0.2, 0.82), (-0.42, -0.5, 0.85)]
        m.surface = CLOTH
        m.tube(path[:2], 0.13, "HULL_DARK", sides=6)
        m.surface = None
        m.tube(path[1:], 0.13, "HULL", sides=6, caps=True)
    m.box((0.66, 0.42, 0.2), (0, 0, 0.6), "ASH_DARK", bevel=0)
    m.box((0.74, 0.5, 0.42), (0, 0, 0.78), "HULL_DARK", narrow=(1.05, 1.0), bevel=0.05)
    m.slab([(-0.36, 0.82), (-0.22, 0.78), (-0.22, 1.16), (-0.3, 1.16)], 0.52, (0, 0, 0), "HULL", bevel=0.03)
    if not down:
        m.box((0.5, 0.22, 0.5), (0, 0.34, 0.68), "HULL_DARK", bevel=0.04)
    m.drum(0.33, 0.09, (0, 0, 1.18), "HULL_DARK", sides=10, upper=0.3)
    # A gray helmet with a crest, and a slit in place of the crew's wide visor.
    head = (0, -0.01, 1.48)
    ball(m, head, (0.335, 0.34, 0.33), "HULL", height=(-62, 90), steps=(10, 5))
    ball(m, head, (0.352, 0.358, 0.35), "LAMP", around=(-50, 50), height=(-14, 6), steps=(5, 1))
    m.box((0.14, 0.6, 0.14), (0, 0.02, 1.74), "PAINT", bevel=0.03)
    # The gun: a long barrel, a thick body and a stock. It points ahead, or lies along the body.
    if down:
        m.box((0.16, 0.16, 1.05), (1.25, 0.2, 0.0), "HULL_DARK", bevel=0)
        m.tube([(1.25, 0.2, 1.0), (1.25, 0.2, 1.8)], 0.055, "HULL", sides=5, caps=True)
    else:
        m.box((0.17, 0.95, 0.22), (0.3, -0.3, 0.86), "HULL_DARK", bevel=0.02)
        m.tube([(0.3, -0.75, 0.98), (0.3, -1.6, 0.98)], 0.055, "HULL", sides=5, caps=True)
        m.box((0.13, 0.2, 0.13), (0.3, -1.5, 0.915), "HULL_DARK", bevel=0)
    # The shield: three upright plates, bent back at the sides, with a painted band near the top.
    ahead, off, low = (0.2, -1.3, 0.1) if down else (-0.68, -0.5, 0.42)
    for x, turn, wide in ((-0.27, -24, 0.26), (0, 0, 0.32), (0.27, 24, 0.26)):
        back = 0.045 if x else 0
        m.box((wide, 0.08, 0.95), (off + x, ahead + back, low), "HULL", turn=turn, bevel=0)
        m.box((wide, 0.1, 0.16), (off + x, ahead + back, low + 0.7), "PAINT", turn=turn, bevel=0)
    if down:
        bmesh.ops.transform(m.whole, matrix=Matrix.Rotation(-math.pi / 2, 4, "X"), verts=m.whole.verts[:])
        low = min(corner.co.z for corner in m.whole.verts)
        ys = [corner.co.y for corner in m.whole.verts]
        bmesh.ops.translate(m.whole, vec=(0, -(min(ys) + max(ys)) / 2, -low), verts=m.whole.verts[:])
    return m


def soldier_down() -> Model:
    return soldier(down=True)


def landing_pad() -> Model:
    """A flat deck, 20 m across, with a pale rim, lamps and a square to land in. It is only 0.1 m high, because the game draws landing zones at 0.25 m."""
    m = Model("landing_pad_low", "crews", 1000)
    # Its corners reach a little over 10 m, so that its flat sides measure 20 m across.
    rim = 10 / math.cos(math.radians(180 / 24))
    m.lathe([(rim, 0), (9.8, 0.08), (9.2, 0.08), (9.1, 0.05), (5.0, 0.05), (4.9, 0.08), (4.5, 0.08), (4.4, 0.05), (0, 0.05)], (0, 0, 0),
            ["HULL", "HULL", "HULL_DARK", "HULL_DARK", "HULL", "HULL", "HULL", "HULL_DARK"], sides=24)
    for step in range(8):
        a = math.radians(step * 45 + 22.5)
        m.box((0.9, 0.35, 0.02), (9.38 * math.cos(a), 9.38 * math.sin(a), 0.08), "LAMP", turn=math.degrees(a) + 90)
        m.box((0.3, 3.4, 0.04), (7 * math.cos(a), 7 * math.sin(a), 0.045), "HULL", turn=math.degrees(a) + 90, bevel=0)
    return m


def person(suit: str, down: bool) -> Callable[[], Model]:
    """A function that build.py can call for one suit, standing or lying down."""
    def maker() -> Model:
        return crew(down, suit)

    maker.__name__ = "crew" + (f"_{suit}" if suit else "") + ("_down" if down else "")
    return maker


MODELS = [person(suit, down) for suit in ("", "padded_suit", "runner_frame", "plated_suit", "hot_cutter") for down in (False, True)] + [soldier, soldier_down, landing_pad]
