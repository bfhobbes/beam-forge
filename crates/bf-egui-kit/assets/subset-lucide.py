"""Rebuilds lucide-subset.ttf: only the Lucide icons the kit names.

Lucide's font has about 2,500 icons (1 MB); the kit embeds the few it uses.
Run with fontTools installed (pip install fonttools), from this folder:

    npm pack lucide-static   # then extract it next to this script
    python subset-lucide.py package/font

It writes lucide-subset.ttf and prints the codepoints for src/icons.rs.
Add an icon here and to `Icon` in src/icons.rs together.
"""

import json
import sys
from pathlib import Path

from fontTools import subset

ICONS = [
    "arrow-down-to-line", "cable", "check", "chevron-down", "copy", "door-closed",
    "door-open", "eraser", "hand", "image-down", "maximize", "pause", "play",
    "radio", "rotate-ccw", "save", "search", "siren", "trash-2", "unplug",
    "wind", "x", "zap",
]

font = Path(sys.argv[1])
codepoints = json.loads((font / "codepoints.json").read_text())
unicodes = [codepoints[name] for name in ICONS]
options = subset.Options()
options.glyph_names = False
options.notdef_outline = True
# Icons are looked up by codepoint. Lucide's ligature table (icon names as
# ligatures) is not needed and fontTools can't read it.
options.drop_tables += ["GSUB", "GPOS", "GDEF"]
options.layout_features = []
loaded = subset.load_font(str(font / "lucide.ttf"), options)
subsetter = subset.Subsetter(options)
subsetter.populate(unicodes=unicodes)
subsetter.subset(loaded)
subset.save_font(loaded, str(Path(__file__).with_name("lucide-subset.ttf")), options)
for name in ICONS:
    print(name, f"U+{codepoints[name]:04X}")
