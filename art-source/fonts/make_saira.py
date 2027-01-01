#!/usr/bin/env python3
"""Cut the interface font, Saira Semi Condensed, out of the variable font Saira.

Run: python3 art-source/fonts/make_saira.py <Saira[wdth,wght].ttf>

Needs fontTools. The variable font is at https://github.com/google/fonts/tree/main/ofl/saira.
Version 1.101 was used. The ready-made semi condensed files there are older: their digits differ in
width, so a running clock would jump. These have digits of one width, as the feature `tnum`.

Writes one file for each weight to game/art/fonts/.
"""

import sys
from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

FONTS = Path(__file__).resolve().parents[2] / "game" / "art" / "fonts"
SEMI_CONDENSED = 87.5
# As tall as Open Sans, the engine's font. Saira's own lines are a sixth taller, which leaves less
# room on a phone. Only doubled Vietnamese accents reach out, by a twentieth of the text size.
ASCENT, DESCENT = 1069, 293
WEIGHTS = {"semibold": ("SemiBold", 600), "bold": ("Bold", 700)}


def main() -> None:
    for name, (style, weight) in WEIGHTS.items():
        # Keep the date of the source, so that the same source gives the same file.
        source = TTFont(sys.argv[1], recalcTimestamp=False)
        font = instancer.instantiateVariableFont(source, {"wdth": SEMI_CONDENSED, "wght": weight})
        family = "Saira Semi Condensed"
        names = {1: f"{family} {style}", 2: "Regular", 4: f"{family} {style}", 16: family, 17: style}
        names[6] = names[3] = f"SairaSemiCondensed-{style}"
        for number, text in names.items():
            font["name"].setName(text, number, 3, 1, 0x409)
        font["OS/2"].usWeightClass = weight
        font["OS/2"].usWidthClass = 4
        font["hhea"].ascent = font["OS/2"].sTypoAscender = font["OS/2"].usWinAscent = ASCENT
        font["hhea"].descent = font["OS/2"].sTypoDescender = -DESCENT
        font["OS/2"].usWinDescent = DESCENT
        font["hhea"].lineGap = font["OS/2"].sTypoLineGap = 0
        font.save(FONTS / f"saira_{name}.ttf")


if __name__ == "__main__":
    main()
