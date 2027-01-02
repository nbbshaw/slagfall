#!/usr/bin/env python3
"""Draw the white line icons for buttons.

Run: python3 art-source/line_icons.py

Writes one SVG file for each icon to game/art/line_icons/. Never edit the SVG files by hand.

Every icon is drawn on a 32 by 32 grid and stays 2 units from the edges. They are shown as small as
16 layout units, half of that, so lines are thick, gaps are wide and there are few of both. They are
white, and the theme gives them the colour of the words beside them. They have no outline of their
own, so they belong on a dark plate, never on the map.
"""

from pathlib import Path

FOLDER = Path(__file__).resolve().parent.parent / "game" / "art" / "line_icons"
LINE = 3.6

# Each icon is its lines, and the shapes that are filled.
ICONS: dict[str, tuple[str, str]] = {
    # A house.
    "shelter": ("M4 16 16 5l12 11M8 15v12h16V15", "M13.5 20h5v8h-5z"),
    # A spanner.
    "repair_outpost": ("M5 27 17 15", "M28.8 8.2l-4.6 4.6-4.1-.9-.9-4.1 4.6-4.6a8.6 8.6 0 1 0 5 5z"),
    # A dome with a crack.
    "repair_shield": ("M4 27v-8a12 12 0 0 1 24 0v8zM17 9l-4 6 6 3-4 8", ""),
    # A dome with a plus.
    "new_shield": ("M4 27v-8a12 12 0 0 1 24 0v8zM16 13v10M11 18h10", ""),
    # A hammer.
    "build": ("M15 15v13", "M5 6h16l6 6v3h-6H5z"),
    # An arrow that goes up from a line.
    "upgrade": ("M16 21V7M7.5 14 16 5.5l8.5 8.5M6 27h20", ""),
    # A cross.
    "treat": ("", "M12 4h8v8h8v8h-8v8h-8v-8H4v-8h8z"),
    "cancel": ("M7 7l18 18M25 7 7 25", ""),
    "pause": ("", "M7 5h6v22H7zM19 5h6v22h-6z"),
    "play": ("", "M8 4l20 12L8 28z"),
    # A flag that still stands.
    "last_stand": ("M8 4v25", "M8 4h20l-5 6.5 5 6.5H8z"),
    "metal": ("", "M11 6h10l2.5 9h-15zM4.5 18h9l2 9H2.5zM18.5 18h9l2 9h-13z"),
    # A tall cut crystal.
    "rare_metal": ("M16 4.5 24 13l-8 15L8 13zM8 13h16", ""),
    # Arrows both ways.
    "move": ("M5 16h22M10 10l-6 6 6 6M22 10l6 6-6 6", ""),
    # A mast that calls.
    "beacon": ("M4.5 13a12 12 0 0 1 23 0M10 15a6.4 6.4 0 0 1 12 0", "M14 15h4l4 14H10z"),
    # Blocks, one half a step over the others.
    "walls": ("", "M3 17h12v10H3zM17 17h12v10H17zM10 5h12v10H10z"),
    # A box on a belt.
    "belt": ("M9 20h14a4.2 4.2 0 0 1 0 8.4H9A4.2 4.2 0 0 1 9 20z", "M9 4h14v12H9z"),
    # A road that runs away from you.
    "road": ("M11 4 5 28M21 4l6 24M16 5v4M16 14v5M16 24v4", ""),
    "truck": ("", "M2 7h16v12H2zM20.5 11H26l4 5v3h-9.5zM8 21.5a3.8 3.8 0 1 0 .1 0zM24 21.5a3.8 3.8 0 1 0 .1 0z"),
    # A hall with a sawtooth roof.
    "workshop": ("", "M3 28V11l8 6v-6l8 6V4h5l1 9 4 2v13z"),
    # A person and a plus.
    "hire": ("M25 5v10M20 10h10", "M11 5a5.2 5.2 0 1 0 .1 0zM3 28v-6l4-5h8l4 5v6z"),
    # A round charge with a burning fuse.
    "charge": ("M19 11l4-5h5", "M13 11a9 9 0 1 0 .1 0z"),
    # A barrel on a stand.
    "ground_gun": ("M14 14 27 5", "M8 11h12v8h4l3 9H5l3-9z"),
    # A guard rig: a box with two barrels, on legs.
    "rig": ("M10 17 5 29M22 17l5 12", "M7 8h18v10H7zM10 2h4v7h-4zM18 2h4v7h-4z"),
    # A bolt in a box.
    "generator": ("M4 7h24v20H4z", "M17.5 10 10 18.5h5L14 25l8-9h-5z"),
    # A bit that points down.
    "drill": ("", "M5 3h22v5H5zM9 10.5h14l-1.6 5H10.6zM11.4 18h9.2L19 23h-6zM13.8 25.5h4.4L16 30z"),
    "more": ("", "M4 13.5h5v5H4zM13.5 13.5h5v5h-5zM23 13.5h5v5h-5z"),
    "warning": ("M16 5.5 28 27H4zM16 13v6", "M14.2 21.5h3.6v3.4h-3.6z"),
    # Three people.
    "crews": (
        "",
        "M16 4a4.4 4.4 0 1 0 .1 0zM9.5 28v-9l3-4h7l3 4v9zM5 9a3.2 3.2 0 1 0 .1 0zM1.5 26v-7l2-2.5h4V26z"
        "M27 9a3.2 3.2 0 1 0 .1 0zM24.5 26v-9.5h4l2 2.5v7z",
    ),
    # A person and an arrow back.
    "fetch": ("M30 16H19M23.5 10.5 18 16l5.5 5.5", "M9.5 5a4.6 4.6 0 1 0 .1 0zM2.5 28v-7l3.5-4.5h6l3 3.5v8z"),
    # A bowl with steam.
    "food": ("M12 11c-3-3 3-4 0-7.5M20 11c-3-3 3-4 0-7.5", "M3 15h26a13 13 0 0 1-26 0z"),
    # A standing stone with two lines of writing.
    "memorial": ("M9 26V11l7-6 7 6v15M4 27.5h24M12.5 14h7M12.5 20.5h7", ""),
    "list": ("M11 7h17M11 16h17M11 25h17", "M4 5h4v4H4zM4 14h4v4H4zM4 23h4v4H4z"),
    # A window with a bar on top.
    "menu": ("M5 7h22v19H5z", "M5 7h22v6H5z"),
    # A hand that points.
    "hint": ("", "M11 4.5a2 2 0 0 1 4 0V13l10 2.5 2 2.5-2 10H13L5 19l2-2.5 4 2.5z"),
    # A double chevron.
    "machines": ("M6 8l10 8 10-8M6 17l10 8 10-8", ""),
    "info": ("", "M13.5 4h5v5h-5zM11 12h7.5v11.5H22V28H10v-4.5h3.5v-7H11z"),
    "arrow": ("M4 16h22M18 7l9 9-9 9", ""),
}


def draw(lines: str, shapes: str) -> str:
    parts = ['<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">']
    if lines:
        parts.append(f'<path d="{lines}" fill="none" stroke="#ffffff" stroke-width="{LINE}"/>')
    if shapes:
        parts.append(f'<path d="{shapes}" fill="#ffffff"/>')
    return "\n".join([*parts, "</svg>", ""])


def main() -> None:
    FOLDER.mkdir(exist_ok=True)
    for name, (lines, shapes) in ICONS.items():
        (FOLDER / f"{name}.svg").write_text(draw(lines, shapes), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
