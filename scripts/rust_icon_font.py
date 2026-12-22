#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/20 01:49:52.201253
Revised: 2026/12/23 00:01:07.073218

The icon font of the Rust app: the Material Icons the Python app draws with (Google, Apache 2.0), cut down to the
glyphs ``crates/ui/shared/src/icons.rs`` names and renamed, so an installed copy is never drawn instead. Run it from
the repo root after adding an icon there:

    uv run python scripts/rust_icon_font.py [MaterialIcons-Regular.otf]

Without an argument it takes the copy in the Flet client the Python app runs on (``~/.flet``). To look an icon's
character up, ``--find star`` lists every glyph with that word in its name.
"""

import argparse
import logging
import re
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

logger = logging.getLogger("bounty_board.scripts.rust_icon_font")

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / "crates" / "ui" / "shared" / "src" / "icons.rs"
OUT = ROOT / "crates" / "ui" / "shared" / "assets" / "fonts" / "bounty-board-icons.otf"
FAMILY = "Bounty Board Icons"
GLYPH = re.compile(r"=> '\\u\{([0-9a-f]+)\}'")


def flet_copy() -> Path:
    """The Material Icons font of the newest Flet client on this PC."""
    found = sorted(Path.home().glob(".flet/client/*/flet/data/flutter_assets/fonts/MaterialIcons-Regular.otf"))
    if not found:
        raise SystemExit("no Flet client under ~/.flet: run the Python app once, or name the font file")
    return found[-1]


def wanted() -> set[int]:
    return {int(code, 16) for code in GLYPH.findall(ICONS.read_text(encoding="utf-8"))}


def rename(font: TTFont) -> None:
    """Give the font its own name, as its licence asks of a changed copy."""
    names = {1: FAMILY, 3: FAMILY, 4: FAMILY, 6: FAMILY.replace(" ", ""), 16: FAMILY}
    table = font["name"]
    for record in list(table.names):
        if record.nameID in names:
            table.setName(names[record.nameID], record.nameID, record.platformID, record.platEncID, record.langID)
    cff = font["CFF "].cff
    cff.fontNames[0] = names[6]
    cff.topDictIndex[0].FullName = cff.topDictIndex[0].FamilyName = FAMILY


def unicode_map(font: TTFont, source: Path) -> dict[int, str]:
    """The font's characters and their glyph names; a font without a Unicode map cannot be cut by character."""
    cmap = font.getBestCmap()
    if cmap is None:
        raise SystemExit(f"{source.name} has no Unicode character map")
    return cmap


def cut(source: Path) -> None:
    font = TTFont(source)
    codes = wanted()
    missing = codes - set(unicode_map(font, source))
    if missing:
        raise SystemExit(f"not in {source.name}: {', '.join(hex(code) for code in sorted(missing))}")
    options = subset.Options(name_IDs=["*"], notdef_outline=True, recalc_timestamp=False)
    cutter = subset.Subsetter(options)
    cutter.populate(unicodes=codes)
    cutter.subset(font)
    rename(font)
    font.save(OUT)
    logger.info("%d icons, %d bytes: %s", len(codes), OUT.stat().st_size, OUT.relative_to(ROOT))


def find(source: Path, word: str) -> None:
    for code, name in sorted(unicode_map(TTFont(source), source).items()):
        if word in name:
            logger.info("%s => '\\u{%x}'", name, code)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("font", nargs="?", type=Path, help="MaterialIcons-Regular.otf")
    parser.add_argument("--find", metavar="WORD", help="list the glyphs whose name holds WORD")
    arguments = parser.parse_args()
    logging.basicConfig(level=logging.INFO, format="%(message)s")
    logging.getLogger("fontTools").setLevel(logging.WARNING)
    source = arguments.font or flet_copy()
    if arguments.find:
        find(source, arguments.find)
    else:
        cut(source)
    return 0


if __name__ == "__main__":
    sys.exit(main())
