#!/usr/bin/env python3
"""Draw the steel plates behind the game's words and buttons.

Run: python3 art-source/plates.py

Writes one SVG file for each plate to game/art/plates/. Colours are mixed from palette.gd by name, so
run this again after changing one, and never edit the SVG files by hand.

Every plate is 48 by 48 units. What must keep its shape lies within MARGIN units of an edge, and only
the middle stretches. The stripes of a warning repeat instead, so tile that plate from side to side.

It stops when words on a plate would be hard to read, also with the colours for colour-blind players.
"""

import re
from pathlib import Path

ART = Path(__file__).resolve().parent.parent / "game" / "art"
SIZE = 48
MARGIN = 12
CUT = 9
LOW_CUT = 6
EASY_TO_READ = 4.5

SOURCE = (ART / "palette.gd").read_text(encoding="utf-8")
PALETTE = dict(re.findall(r'const (\w+) := Color\("(#\w{6})"\)', SOURCE))
FRIENDLY = PALETTE | dict(re.findall(r'^\t(\w+): Color\("(#\w{6})"\)', SOURCE, re.MULTILINE))

Gradient = list[tuple[float, str]]


def mix(first: str, second: str, share: float) -> str:
    """`share` of the second colour in the first. Both are names in the palette or values."""
    pair = [PALETTE.get(colour, colour) for colour in (first, second)]
    parts = [[int(colour[at : at + 2], 16) for at in (1, 3, 5)] for colour in pair]
    return "#" + "".join(f"{round(a + (b - a) * share):02x}" for a, b in zip(*parts))


def contrast(first: str, second: str) -> float:
    def light(colour: str) -> float:
        parts = [int(colour[at : at + 2], 16) / 255 for at in (1, 3, 5)]
        red, green, blue = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in parts]
        return 0.2126 * red + 0.7152 * green + 0.0722 * blue

    high, low = sorted([light(first), light(second)], reverse=True)
    return (high + 0.05) / (low + 0.05)


BLACK = mix("ASH_DARK", "#101418", 0.6)
WORDS = mix("HULL_LIGHT", "SLAG_CORE", 0.45)
WORDS_OFF = mix("HULL", "HULL_LIGHT", 0.35)

STEEL_EDGE = [(0, mix("HULL", "HULL_LIGHT", 0.4)), (0.3, mix("HULL", "HULL_DARK", 0.4)), (1, mix("HULL_DARK", BLACK, 0.6))]
BRIGHT_EDGE = [(0, WORDS), (0.3, mix("HULL", "HULL_LIGHT", 0.6)), (1, "HULL")]
CHOSEN_EDGE = [(0, mix("PAINT", "#ffffff", 0.85)), (0.3, mix("PAINT", "#ffffff", 0.45)), (1, mix("PAINT", "#ffffff", 0.15))]
PANEL = [(0, mix("HULL_DARK", BLACK, 0.55)), (1, mix("HULL_DARK", BLACK, 0.8))]
RAISED = [(0, mix("HULL_DARK", BLACK, 0.15)), (1, mix("HULL_DARK", BLACK, 0.72))]
HOVERED = [(0, mix("HULL_DARK", "HULL", 0.2)), (1, mix("HULL_DARK", BLACK, 0.4))]
CHOSEN = [(0, mix("PAINT", BLACK, 0.34)), (1, mix("PAINT", BLACK, 0.52))]
FLAT = [(0, mix("HULL_DARK", BLACK, 0.75)), (1, mix("HULL_DARK", BLACK, 0.75))]
SUNK = [(0, BLACK), (1, mix("HULL_DARK", BLACK, 0.85))]
FLAT_EDGE = [(0, mix("HULL_DARK", "HULL", 0.25)), (1, mix("HULL_DARK", BLACK, 0.3))]


def warm(colour: str) -> Gradient:
    return [(0, mix(BLACK, colour, 0.14)), (1, mix(BLACK, colour, 0.08))]


def outline(inset: float, cut: float) -> str:
    """A square with its corners cut off. The edge is as wide along the cuts as along the sides."""
    near, far = inset, SIZE - inset
    cut += 2 * inset - 2**0.5 * inset - inset
    corners = [
        (near + cut, near), (far - cut, near), (far, near + cut), (far, far - cut),
        (far - cut, far), (near + cut, far), (near, far - cut), (near, near + cut),
    ]  # fmt: skip
    return "M" + "L".join(f"{x:.2f} {y:.2f}" for x, y in corners) + "z"


def gradient(name: str, steps: Gradient) -> str:
    stops = "".join(f'<stop offset="{at}" stop-color="{PALETTE.get(colour, colour)}"/>' for at, colour in steps)
    return (
        f'<linearGradient id="{name}" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="{SIZE}">'
        f"{stops}</linearGradient>"
    )


def plate(
    edge: Gradient, fill: Gradient | None, cut: float = CUT, wide: float = 2, rivets: bool = False, stripes: str = "", strip: float = 0
) -> str:
    lines = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{SIZE}" height="{SIZE}" viewBox="0 0 {SIZE} {SIZE}">']
    lines.append(f"<defs>{gradient('edge', edge)}{gradient('fill', fill) if fill else ''}</defs>")
    # The fill reaches a little under the edge, which is a ring, so that no gap shows between them.
    if fill:
        lines.append(f'<path d="{outline(wide - 0.5, cut)}" fill="url(#fill)"/>')
    ring = f"{outline(0, cut)} {outline(wide, cut)}"
    lines.append(f'<path d="{ring}" fill="url(#edge)" fill-rule="evenodd"/>')
    if stripes:
        lines += [f'<path d="{shape}" fill="{stripes}"/>' for shape in stripe_shapes(wide, cut)]
    if strip:
        # As high as `strip`, between the cut corners. It tells a chosen button apart without colour.
        ends = [(cut, 0), (SIZE - cut, 0), (SIZE - cut + strip, strip), (cut - strip, strip)]
        lines.append(f'<path d="M{"L".join(f"{x} {y}" for x, y in ends)}z" fill="{WORDS}"/>')
    if rivets:
        for x in (MARGIN - 2.5, SIZE - MARGIN + 2.5):
            lines.append(f'<circle cx="{x}" cy="{MARGIN - 2.5}" r="1.7" fill="{mix("HULL", "HULL_LIGHT", 0.2)}"/>')
    return "\n".join([*lines, "</svg>", ""])


def stripe_shapes(wide: float, cut: float) -> list[str]:
    """Slanted stripes along the top. They repeat every 12 units, so the middle can be tiled."""
    top, bottom, lean, every, thick = wide + 1, MARGIN - 3, 3, 12, 6
    shapes = []
    for start in range(-every, SIZE + every, every):
        corners = [(start + lean, top), (start + lean + thick, top), (start + thick, bottom), (start, bottom)]
        # Only whole stripes that stay clear of the cut corners.
        if all(cut + 1 <= x + y and cut + 1 <= SIZE - x + y and wide < x < SIZE - wide for x, y in corners):
            shapes.append("M" + "L".join(f"{x} {y}" for x, y in corners) + "z")
    return shapes


def plates(colours: dict[str, str]) -> dict[str, tuple[str, Gradient | None, list[str]]]:
    """The drawing of each plate, its fill, and the colours of the words that lie on it."""
    danger = colours["DANGER"]
    danger_edge = [(0, danger), (1, danger)]
    machine = colours["MACHINE"]
    machine_edge = [(0, machine), (1, machine)]
    lamp_edge = [(0, colours["LAMP"]), (1, mix(colours["LAMP"], "HULL_DARK", 0.5))]
    meant = [WORDS, danger, colours["LAMP"]]
    return {
        "panel": (plate(STEEL_EDGE, PANEL, rivets=True), PANEL, meant),
        "panel_low": (plate(STEEL_EDGE, PANEL, cut=LOW_CUT), PANEL, meant),
        "notice": (plate(lamp_edge, PANEL, cut=LOW_CUT), PANEL, meant),
        "warning": (plate(danger_edge, warm(danger), stripes=danger), warm(danger), meant),
        "machines": (plate(machine_edge, warm(machine), cut=LOW_CUT), warm(machine), [WORDS, machine]),
        "button": (plate(STEEL_EDGE, RAISED), RAISED, [WORDS]),
        "button_hover": (plate(BRIGHT_EDGE, HOVERED), HOVERED, [WORDS]),
        "button_pressed": (plate(FLAT_EDGE, SUNK), SUNK, [WORDS]),
        "button_chosen": (plate(CHOSEN_EDGE, CHOSEN, strip=4), CHOSEN, [WORDS]),
        "button_main": (plate(CHOSEN_EDGE, CHOSEN), CHOSEN, [WORDS]),
        "button_off": (plate(FLAT_EDGE, FLAT), FLAT, [WORDS_OFF]),
        "button_focus": (plate([(0, colours["LAMP"]), (1, colours["LAMP"])], None, wide=3), None, []),
        "text_box": (plate(FLAT_EDGE, SUNK, cut=LOW_CUT), SUNK, [WORDS, WORDS_OFF]),
        "scroll_handle": (plate(BRIGHT_EDGE, [(0, "HULL"), (1, "HULL")], cut=4), None, []),
        "tag": (plate(STEEL_EDGE, FLAT, cut=LOW_CUT), FLAT, meant),
        "tag_chosen": (plate(CHOSEN_EDGE, CHOSEN, cut=LOW_CUT, strip=3), CHOSEN, [WORDS]),
    }


def check(name: str, fill: Gradient | None, words: list[str]) -> float:
    found = [contrast(word, PALETTE.get(colour, colour)) for _, colour in fill or [] for word in words]
    if found and min(found) < EASY_TO_READ:
        raise SystemExit(f"Words on {name} have a contrast of only {min(found):.2f} to 1")
    return min(found, default=0)


def main() -> None:
    folder = ART / "plates"
    folder.mkdir(exist_ok=True)
    print("words", WORDS, "words that are off", WORDS_OFF)
    friendly = plates(FRIENDLY)
    for name, (drawing, fill, words) in plates(PALETTE).items():
        print(f"{name}: {check(name, fill, words):.1f}, friendly {check(name, *friendly[name][1:]):.1f}")
        (folder / f"{name}.svg").write_text(drawing, encoding="utf-8", newline="\n")
        # Colours with a meaning change for colour-blind players, so those plates come twice.
        if friendly[name][0] != drawing:
            (folder / f"{name}_friendly.svg").write_text(friendly[name][0], encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
