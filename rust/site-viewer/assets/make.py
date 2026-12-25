"""Cuts the app's own Inter to what the viewer draws text with: python make.py (needs fonttools)."""
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

HERE = Path(__file__).parent
RANGES = [(0x20, 0x17F), (0x218, 0x21B), (0x2B0, 0x36F), (0x370, 0x3FF), (0x400, 0x45F), (0x490, 0x491),
          (0x1E80, 0x1E9E), (0x2010, 0x2044), (0x20A0, 0x20BF), (0x2116, 0x2122), (0x2190, 0x2199),
          (0x2200, 0x2265), (0x25A0, 0x25CF), (0x2713, 0x2717)]
font = TTFont(HERE / "../../shared/bundled-fonts/assets/InterVariable.ttf")
options = subset.Options()
options.layout_features = ["kern", "mark", "mkmk", "ccmp", "locl", "calt", "liga"]
options.hinting = False
options.name_IDs = [0, 1, 2, 5, 13, 14]
cut = subset.Subsetter(options)
cut.populate(unicodes=[code for first, last in RANGES for code in range(first, last + 1)])
cut.subset(font)
font.save(HERE / "inter-viewer.ttf")
