#!/usr/bin/env python3
"""Draw the interface icons in the Slagfall palette.

Run: python3 art-source/icons.py

Writes one SVG file for each icon to game/art/icons/. Colours come from
palette.gd by name, so run this again after changing one, and never edit the
SVG files by hand.

Every icon is drawn on a 32 by 32 grid. Its shapes stay 2 units from the edges, to
leave room for a thick ASH_DARK outline around them all. The outline makes an icon
show on dark panels, light buttons and the map.

Show icons at 24 layout units or larger. Below that the puffs of smoke cannot be
counted, and they are what tells the steps of heat apart without colour.
"""

import math
import re
from pathlib import Path

ART = Path(__file__).resolve().parent.parent / "game" / "art"

# A shape is a palette colour and an SVG path.
Shapes = list[tuple[str, str]]

# Where the puffs of smoke go, for each number of them.
PUFFS = {0: [], 1: [(16, 7)], 2: [(10.5, 7), (21.5, 6)], 3: [(6, 8), (16, 5.5), (26, 8)]}


def bubble(x: float, y: float, radius: float) -> str:
    """A ring with eight corners."""
    def way(size: float, turn: int) -> str:
        corners = [(x + size * math.cos(turn * math.tau * i / 8 + math.pi / 8),
                    y + size * math.sin(turn * math.tau * i / 8 + math.pi / 8)) for i in range(8)]
        return "M" + "L".join(f"{a:.1f} {b:.1f}" for a, b in corners) + "z"

    # The hole runs the other way round, so that it stays empty.
    return way(radius, 1) + way(radius - 2.6, -1)


def slag(glow: str, puffs: int) -> Shapes:
    """A lump with a dark crust around its sides, a hot top, and one puff for each step of heat."""
    smoke = [("HULL", f"M{x} {y}m-4 0l2-3.5h4l2 3.5-2 3.5h-4z") for x, y in PUFFS[puffs]]
    return [
        *smoke,
        ("HULL_DARK", "M3 27v-5l5-5 8-2 8 2 5 5v5l-3 2H6z"),
        (glow, "M3 22l5-5 8-2 8 2 5 5-6 1-3 4-4-3-5 2-3-3z"),
    ]


def frost() -> Shapes:
    """A star with six arms, each with two short branches, as on the ground."""
    strokes = []
    for arm in range(6):
        way = math.tau * arm / 6 + math.tau / 12
        strokes.append(stroke(16, 16, way, 13.5, 2.6))
        fork = (16 + 7.5 * math.cos(way), 16 + 7.5 * math.sin(way))
        strokes += [stroke(*fork, way + side * math.tau / 6, 5, 2.2) for side in (-1, 1)]
    return [("FROST", path) for path in strokes]


def stroke(x: float, y: float, way: float, length: float, thick: float) -> str:
    along = (math.cos(way) * length, math.sin(way) * length)
    side = (-math.sin(way) * thick / 2, math.cos(way) * thick / 2)
    corners = [
        (x + side[0], y + side[1]),
        (x + along[0] + side[0], y + along[1] + side[1]),
        (x + along[0] - side[0], y + along[1] - side[1]),
        (x - side[0], y - side[1]),
    ]
    return "M" + " ".join(f"{a:.1f} {b:.1f}" for a, b in corners) + "z"


# Shapes run from back to front.
ICONS: dict[str, Shapes] = {
    # Upright, with a round helmet and a dark visor.
    "crew": [
        ("HULL_LIGHT", "M12 3h8l3 3v5l-3 3h-8l-3-3V6z"),
        ("ASH_DARK", "M12 7h8v3.5h-8z"),
        ("HULL_LIGHT", "M10 16h12l4 3v6h-4v4h-5v-4h-2v4h-5v-4H6v-6z"),
    ],
    # Three stacked bars.
    "metal": [
        ("HULL", "M11 7h10l2.5 8h-15z"),
        ("HULL", "M4.5 18h9l2 9H2.5z"),
        ("HULL", "M18.5 18h9l2 9h-13z"),
    ],
    # A tall cut crystal with one darker face.
    "rare_metal": [
        ("SLAG_CORE", "M16 2.5 24.5 11 21 26l-5 3.5L11 26 7.5 11z"),
        ("HULL", "M16 13l8.5-2L21 26l-5 3.5z"),
    ],
    # A smooth dome over the post that makes it.
    "shield": [
        ("SHIELD", "M2.5 27V18a13.5 13.5 0 0 1 27 0v9h-4V18a9.5 9.5 0 0 0-19 0v9z"),
        ("HULL", "M14 16h4l1.5 8h2.5v3H10v-3h2.5z"),
    ],
    # Three wavy bars, as on the ground.
    "acid_fog": [
        ("FOG", "M8 6q4-3 8 0t8 0a2 2 0 0 1 0 4q-4 3-8 0t-8 0a2 2 0 0 1 0-4z"),
        ("FOG", "M5 14q4-3 8 0t8 0a2 2 0 0 1 0 4q-4 3-8 0t-8 0a2 2 0 0 1 0-4z"),
        ("FOG", "M10 22q4-3 8 0t8 0a2 2 0 0 1 0 4q-4 3-8 0t-8 0a2 2 0 0 1 0-4z"),
    ],
    "cold_snap": frost(),
    # Pointed grains that all fly the same way.
    "dust_storm": [
        ("GRIT", f"M{x - length} {y}L{x} {y - 2.6}L{x + length} {y}L{x} {y + 2.6}z")
        for x, y, length in [(12, 6, 7), (22, 12.5, 7), (9, 16, 6.5), (20, 21, 7), (10, 26, 6.5)]
    ],
    # An arrow to the east. The game turns it to where the wind blows.
    "gale": [
        ("WIND", "M4 12.5H17V6L29 16L17 26V19.5H4z"),
    ],
    # Hollow bubbles, as on the ground.
    "spore_bloom": [
        ("SPORES", bubble(x, y, radius)) for x, y, radius in [(11.5, 19, 8.5), (23, 11, 6), (24.5, 24.5, 4.5)]
    ],
    # A disc with loose rays, as on the ground.
    "solar_flare": [
        ("FLARE", "M16 9.5l4.6 1.9 1.9 4.6-1.9 4.6-4.6 1.9-4.6-1.9L9.5 16l1.9-4.6z"),
        ("FLARE", "M14.6 2h2.8v4.5h-2.8zM14.6 25.5h2.8V30h-2.8zM2 14.6h4.5v2.8H2zM25.5 14.6H30v2.8h-4.5z"),
        ("FLARE", "M5.1 7.1l2-2 3.2 3.2-2 2zM21.7 23.7l2-2 3.2 3.2-2 2zM24.9 5.1l2 2-3.2 3.2-2-2zM8.3 21.7l2 2-3.2 3.2-2-2z"),
    ],
    # The number is the simulation's heat, as in the slag models.
    "slag_heat_0": slag("SLAG_COLD", 0),
    "slag_heat_1": slag("SLAG_DULL", 1),
    "slag_heat_2": slag("SLAG", 2),
    "slag_heat_3": slag("SLAG_CORE", 3),
}


def draw(shapes: Shapes, palette: dict[str, str]) -> str:
    edge = palette["ASH_DARK"]
    lines = ['<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">']
    outline = " ".join(path for _, path in shapes)
    lines.append(f'<path d="{outline}" fill="{edge}" stroke="{edge}" stroke-width="3" stroke-linejoin="round"/>')
    lines += [f'<path d="{path}" fill="{palette[colour]}"/>' for colour, path in shapes]
    return "\n".join([*lines, "</svg>", ""])


def main() -> None:
    source = (ART / "palette.gd").read_text(encoding="utf-8")
    palette = dict(re.findall(r'const (\w+) := Color\("(#\w{6})"\)', source))
    folder = ART / "icons"
    folder.mkdir(exist_ok=True)
    for name, shapes in ICONS.items():
        (folder / f"{name}.svg").write_text(draw(shapes, palette), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
