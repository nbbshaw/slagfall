#!/usr/bin/env python3
"""Build the crew figure from plain shapes.

Run: python3 art-source/build_crews.py

Writes game/art/crews/crew.glb, 1.8 metres tall and facing +Z. The figure is a
stack of simple blocks, with a large helmet because the camera looks down on it.
Its lit visor says that somebody is inside. Keep it under 500 triangles, because
there will be many crews on screen.

Needs numpy and Pillow, like repaint.py, which it shares the palette with.
"""

import numpy as np

from repaint import ART, Writer, places_in, read_palette

GLOW = ["LAMP"]
# A level of a block: height, centre x, centre z, width, depth.
Level = tuple[float, float, float, float, float]


class Figure:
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


def crew() -> Figure:
    figure = Figure()
    for side in (-1, 1):
        leg = 0.17 * side
        figure.block(
            [(0, leg, 0.05, 0.27, 0.42), (0.2, leg, 0.02, 0.25, 0.32), (0.62, leg, 0, 0.25, 0.3)],
            ["HULL_DARK", "HULL_LIGHT"],
        )
        figure.block(
            [
                (0.5, 0.52 * side, 0.04, 0.2, 0.22),
                (0.68, 0.49 * side, 0.02, 0.2, 0.22),
                (0.92, 0.42 * side, 0, 0.21, 0.26),
                (1.16, 0.36 * side, 0, 0.2, 0.28),
            ],
            ["HULL_DARK", "HULL_LIGHT", "RUST"],
        )
    figure.block(
        [(0.58, 0, 0, 0.58, 0.36), (0.9, 0, 0, 0.62, 0.42), (1.16, 0, 0, 0.6, 0.4)],
        ["HULL_LIGHT", "RUST"],
        cut=0.2,
    )
    # The air pack, with a work light on top that shows from above and behind.
    figure.block([(0.62, 0, -0.32, 0.44, 0.26), (1.2, 0, -0.31, 0.4, 0.24)], ["HULL"], cut=0.2)
    figure.block([(1.2, 0, -0.36, 0.2, 0.1), (1.28, 0, -0.36, 0.2, 0.1)], ["LAMP"])
    figure.block(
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
    return figure


if __name__ == "__main__":
    crew().save("crew")
