#!/usr/bin/env python3
"""Writes a tiny font family with one file per weight, for the font matching tests.

Usage: make-weight-fonts.py <out-dir> [<out-dir> ...]
Needs fontTools.
"""
import os
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

FAMILY = "Mason Weight Test"
FACES = [
    (400, "Regular", False),
    (500, "Medium", False),
    (600, "SemiBold", False),
    (700, "Bold", False),
    (800, "ExtraBold", False),
    (900, "Black", False),
    (400, "Italic", True),
]


def box(width):
    pen = TTGlyphPen(None)
    pen.moveTo((50, 0))
    pen.lineTo((50, 700))
    pen.lineTo((width - 50, 700))
    pen.lineTo((width - 50, 0))
    pen.closePath()
    return pen.glyph()


def build(weight, style, italic):
    ps_name = "MasonWeightTest-" + style
    fb = FontBuilder(1000, isTTF=True)
    fb.setupGlyphOrder([".notdef", "space", "a"])
    fb.setupCharacterMap({0x20: "space", 0x61: "a"})
    # Every face has its own advance for "a", so a test can tell which file a typeface came from.
    advance = 400 + weight // 2 + (25 if italic else 0)
    fb.setupGlyf({".notdef": box(500), "space": TTGlyphPen(None).glyph(), "a": box(advance)})
    fb.setupHorizontalMetrics({".notdef": (500, 50), "space": (250, 0), "a": (advance, 50)})
    fb.setupHorizontalHeader(ascent=800, descent=-200)
    fb.setupNameTable({
        "familyName": FAMILY if style in ("Regular", "Italic", "Bold") else FAMILY + " " + style,
        "styleName": style if style in ("Regular", "Italic", "Bold") else "Regular",
        "typographicFamily": FAMILY,
        "typographicSubfamily": style,
        "uniqueFontIdentifier": ps_name,
        "fullName": FAMILY + " " + style,
        "psName": ps_name,
    })
    selection = 0x01 if italic else (0x20 if weight == 700 else 0x40)
    fb.setupOS2(usWeightClass=weight, fsSelection=selection, sTypoAscender=800, sTypoDescender=-200,
                usWinAscent=800, usWinDescent=200)
    fb.setupPost(italicAngle=-10 if italic else 0)
    fb.font["head"].macStyle = (0x02 if italic else 0) | (0x01 if weight >= 700 else 0)
    return ps_name, fb.font


def main():
    for out in sys.argv[1:]:
        os.makedirs(out, exist_ok=True)
        for weight, style, italic in FACES:
            ps_name, font = build(weight, style, italic)
            font.save(os.path.join(out, ps_name + ".ttf"))


if __name__ == "__main__":
    main()
