#!/usr/bin/env python3
"""Build the crew figures and the low landing pad from plain shapes.

Run: python3 art-source/build_crews.py

Writes these models to game/art/crews/:

- crew.glb stands 1.8 metres tall and faces +Z. It is a stack of simple blocks, with
  a large helmet because the camera looks down on it. Its lit visor says that
  somebody is inside.
- crew_down.glb is the same figure flat on its back with its limbs spread, so that
  its outline alone says the crew is down. Its head points to -Z.
- crew_padded_suit.glb, crew_runner_frame.glb and crew_plated_suit.glb are the crew in
  better suits, each with a _down version. Each has its own outline.
- landing_pad_low.glb is 20 metres across and 0.1 metres high, because the game
  draws landing zones 0.25 metres above the ground.

Keep the figures under 500 triangles, because there will be many on screen.

Needs numpy and Pillow, like repaint.py, which it shares the palette with.
"""

import numpy as np

from repaint import ART, Writer, places_in, read_palette

GLOW = ["LAMP"]
# A level of a block: height, centre x, centre z, width, depth.
Level = tuple[float, float, float, float, float]


class Shape:
    def __init__(self) -> None:
        self.faces: list[np.ndarray] = []
        self.colours: list[str] = []

    def face(self, corners: list[np.ndarray], colour: str) -> None:
        for second in range(1, len(corners) - 1):
            self.faces.append(np.array([corners[0], corners[second], corners[second + 1]]))
            self.colours.append(colour)

    def block(self, levels: list[Level], colours: list[str], cut: float = 0, visor: int | None = None) -> None:
        """A block through each level, from the bottom up, with one colour between each two.

        `cut` takes that share off each corner. `visor` lights the front of one layer.
        """
        rings = [ring(level, cut) for level in levels]
        sides = len(rings[0])
        for layer, colour in enumerate(colours):
            low, high = rings[layer], rings[layer + 1]
            for side in range(sides):
                after = (side + 1) % sides
                corners = [low[side], low[after], high[after], high[side]]
                forward = np.cross(corners[1] - corners[0], corners[3] - corners[0])
                lit = layer == visor and forward[2] > 0.3 * np.linalg.norm(forward)
                self.face(corners, "LAMP" if lit else colour)
        self.face(rings[0][::-1], colours[0])
        self.face(rings[-1], colours[-1])

    def lie_down(self) -> None:
        """Tip the shape onto its back and rest it on the ground."""
        self.faces = [face[:, [0, 2, 1]] * [1, 1, -1] for face in self.faces]
        points = np.concatenate(self.faces)
        low, high = points.min(0), points.max(0)
        self.faces = [face - [0, low[1], (low[2] + high[2]) / 2] for face in self.faces]

    def save(self, name: str) -> None:
        positions = np.array(self.faces)
        normals = np.cross(positions[:, 1] - positions[:, 0], positions[:, 2] - positions[:, 0])
        normals /= np.linalg.norm(normals, axis=1, keepdims=True)
        part = {
            "POSITION": positions.reshape(-1, 3).astype("<f4"),
            "NORMAL": normals.repeat(3, axis=0).astype("<f4"),
            "TEXCOORD_0": places_in(read_palette(), self.colours, GLOW).repeat(3, axis=0),
        }
        out = Writer()
        mesh = {"name": name, "primitives": [out.add_part(part)]}
        scene = {"scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": name, "mesh": 0}], "meshes": [mesh]}
        target = ART / "crews" / f"{name}.glb"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(out.pack(scene))
        print(f"{name}: {len(positions)} triangles")


def ring(level: Level, cut: float) -> list[np.ndarray]:
    """The corners of one level, anticlockwise from above."""
    y, x, z, width, depth = level
    w, d, c = width / 2, depth / 2, cut * min(width, depth)
    square = [(w, d), (w, -d), (-w, -d), (-w, d)]
    cuts = [(w - c, d), (w, d - c), (w, c - d), (w - c, -d), (c - w, -d), (-w, c - d), (-w, d - c), (c - w, d)]
    return [np.array([x + across, y, z + along]) for across, along in (cuts if cut else square)]


def crew(down: bool = False, suit: str = "") -> Shape:
    """One of the crew, or one lying `down`. A better `suit` changes the outline, but never the helmet."""
    figure = Shape()
    padded, frame, plated = (suit == name for name in ("padded_suit", "runner_frame", "plated_suit"))
    # How far the arms move out to make room.
    out = 0.2 if padded else 0.1 if plated else 0
    # The frame lifts the whole body off the ground.
    lift = 0.45 if frame else 0

    def block(levels: list[Level], colours: list[str], cut: float = 0, visor: int | None = None) -> None:
        figure.block([(y + lift, *rest) for y, *rest in levels], colours, cut, visor)

    for side in (-1, 1):
        # How far each foot is out to the side.
        foot = (0.42 if down else 0.17) * side
        hip = 0.17 * side
        ankle = foot + (hip - foot) * 0.3
        block(
            [(0, foot, 0.05, 0.27, 0.42), (0.2, ankle, 0.02, 0.25, 0.32), (0.62, hip, 0, 0.25, 0.3)],
            ["HULL_DARK", "HULL_LIGHT"],
        )
        if down:
            # Flung out and up, away from the body.
            arm = [(0.94, 0.34, 0, 0.28), (1.2, 0.6, 0, 0.26), (1.42, 0.82, 0, 0.22), (1.58, 0.94, 0, 0.22)]
            colours = ["RUST", "HULL_LIGHT", "HULL_DARK"]
        else:
            arm = [(0.5, 0.52, 0.04, 0.22), (0.68, 0.49, 0.02, 0.22), (0.92, 0.42, 0, 0.26), (1.16, 0.36, 0, 0.28)]
            colours = ["HULL_DARK", "HULL_LIGHT", "RUST"]
        widths = [0.28] * 4 if down else [0.2, 0.2, 0.21, 0.2]
        levels = [(y, (x + out) * side, z, width, depth) for (y, x, z, depth), width in zip(arm, widths, strict=True)]
        block(levels, colours)
        if padded:
            # Thick rolls round the legs.
            block([(0.2, ankle, 0.02, 0.3, 0.38), (0.35, ankle, 0.02, 0.42, 0.5), (0.52, hip * 1.2, 0, 0.36, 0.42)], ["HULL", "HULL"], cut=0.2)
        if plated:
            # Plates over the shoulders and shins, wider than the helmet.
            high = 1.3 if down else 1.16
            block([(high - 0.3, 0.6 * side, 0, 0.42, 0.62), (high, 0.64 * side, 0, 0.6, 0.72), (high + 0.2, 0.54 * side, 0, 0.36, 0.5)],
                  ["HULL_DARK", "HULL"], cut=0.15)
            block([(0, foot * 1.2, 0.08, 0.38, 0.54), (0.5, hip * 1.2, 0.08, 0.32, 0.36)], ["HULL"], cut=0.15)
        if frame:
            # A long springy leg on the outside, from the hip down to a blade on the ground.
            far = foot + 0.24 * side
            figure.block([(0, far, 0.3, 0.16, 0.5), (0.12, far, 0.12, 0.16, 0.3), (0.62, far, -0.3, 0.16, 0.2)], ["RUST", "HULL"])
            figure.block([(0.54, far, -0.3, 0.22, 0.28), (0.72, far, -0.28, 0.22, 0.28)], ["RUST"])
            figure.block([(0.64, far, -0.28, 0.16, 0.2), (1.2, 0.34 * side, 0.02, 0.16, 0.24)], ["HULL"])
    if padded:
        rolls = [(0.5, 0.74), (0.66, 0.98), (0.8, 0.84), (0.96, 1.0), (1.08, 0.86), (1.2, 0.84)]
        block([(y, 0, 0, width, width * 0.72) for y, width in rolls], ["HULL", "HULL", "RUST", "RUST", "HULL"], cut=0.25)
    else:
        block(
            [(0.58, 0, 0, 0.58, 0.36), (0.9, 0, 0, 0.62, 0.42), (1.16, 0, 0, 0.6, 0.4)],
            ["HULL_LIGHT", "RUST"],
            cut=0.2,
        )
    if plated:
        block([(0.6, 0, 0.12, 0.5, 0.4), (1.12, 0, 0.14, 0.66, 0.5)], ["HULL"], cut=0.15)
    if not down:
        # The air pack, with a work light on top that shows from above and behind.
        block([(0.62, 0, -0.32, 0.44, 0.26), (1.2, 0, -0.31, 0.4, 0.24)], ["HULL"], cut=0.2)
        block([(1.2, 0, -0.36, 0.2, 0.1), (1.28, 0, -0.36, 0.2, 0.1)], ["LAMP"])
    block(
        [
            (1.12, 0, 0.02, 0.46, 0.44),
            (1.24, 0, 0.02, 0.62, 0.6),
            (1.54, 0, 0.02, 0.62, 0.6),
            (1.72, 0, 0.01, 0.52, 0.5),
            (1.8, 0, 0, 0.32, 0.3),
        ],
        ["HULL_DARK", "HULL_LIGHT", "HULL_LIGHT", "HULL_LIGHT"],
        cut=0.27,
        visor=1,
    )
    if down:
        figure.lie_down()
    return figure


def landing_pad() -> Shape:
    """A flat round deck: a pale rim with lamps, and a thin ring to land in."""
    pad = Shape()
    sides = 40
    turns = np.arange(sides + 1) * 2 * np.pi / sides

    def at(radius: float, turn: float, y: float = 0.1) -> np.ndarray:
        return np.array([radius * np.sin(turn), y, radius * np.cos(turn)])

    for side in range(sides):
        start, end = turns[side], turns[side + 1]
        bands = [
            (9.2, 9.8, "LAMP" if side % 5 == 2 else "HULL_LIGHT"),
            (5, 9.2, "HULL_DARK"),
            (4.5, 5, "HULL"),
        ]
        pad.face([at(10, start, 0), at(10, end, 0), at(9.8, end), at(9.8, start)], "HULL")
        for inner, outer, colour in bands:
            pad.face([at(outer, start), at(outer, end), at(inner, end), at(inner, start)], colour)
        pad.face([at(0, 0), at(4.5, start), at(4.5, end)], "HULL_DARK")
    return pad


if __name__ == "__main__":
    crew().save("crew")
    crew(down=True).save("crew_down")
    for better in ("padded_suit", "runner_frame", "plated_suit"):
        crew(suit=better).save(f"crew_{better}")
        crew(down=True, suit=better).save(f"crew_{better}_down")
    landing_pad().save("landing_pad_low")
