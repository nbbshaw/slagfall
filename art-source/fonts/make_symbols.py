"""Makes game/art/fonts/symbols.ttf, a font with the few symbols that the game writes inside its
words. The game's own font does not have them, and phones would each show another one.

    pip install fonttools
    python3 art-source/fonts/make_symbols.py
"""
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

UNITS = 1000
WIDTH = 620
# As tall as capital letters in Open Sans, 714, and a little beyond both ends of them.
TOP, BOTTOM, LEFT, RIGHT = 790, -60, 60, 560


def polygon(corners):
    pen = TTGlyphPen(None)
    pen.moveTo(corners[0])
    for corner in corners[1:]:
        pen.lineTo(corner)
    pen.closePath()
    return pen.glyph()


middle = (LEFT + RIGHT) // 2
side = (TOP + BOTTOM) // 2
glyphs = {
    ".notdef": TTGlyphPen(None).glyph(),
    # Rare metal.
    "crystal": polygon([(middle, TOP), (RIGHT, side), (middle, BOTTOM), (LEFT, side)]),
}
font = FontBuilder(UNITS, isTTF=True)
font.setupGlyphOrder(list(glyphs))
font.setupCharacterMap({0x25C6: "crystal"})
font.setupGlyf(glyphs)
font.setupHorizontalMetrics({name: (WIDTH, LEFT if name != ".notdef" else 0) for name in glyphs})
font.setupHorizontalHeader(ascent=1069, descent=-293)
font.setupNameTable({"familyName": "Slagfall Symbols", "styleName": "Regular"})
font.setupOS2(sTypoAscender=1069, sTypoDescender=-293, usWinAscent=1069, usWinDescent=293)
font.setupPost()
# The same file every time.
font.font["head"].created = font.font["head"].modified = 0
font.font.recalcTimestamp = False
font.save(Path(__file__).parents[2] / "game/art/fonts/symbols.ttf")
