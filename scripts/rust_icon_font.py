#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/20 01:49:52.201253
Revised: 2026/12/23 07:34:38.252064

The app's icon font: Google's Material Icons (Apache 2.0), as Flutter ships them, cut down to the glyphs
``crates/ui/shared/src/icons.rs`` names and renamed, so an installed copy is never drawn instead. Run it from the repo
root after adding an icon there; uv reads the script's own dependencies (fontTools) from the block below, no project
environment needed (or ``pip install fonttools`` and ``python scripts/rust_icon_font.py``):

    uv run scripts/rust_icon_font.py [MaterialIcons-Regular.otf]

The font must be the OpenType (CFF) ``MaterialIcons-Regular.otf`` Flutter ships: in a Flutter SDK it is
``bin/cache/artifacts/material_fonts/materialicons-regular.otf`` (after ``flutter precache``); Google's own
``MaterialIcons-Regular.ttf`` has no CFF table to rename. Without an argument it takes the copy in the newest Flet
desktop client on this PC (``~/.flet/client``, which the 0.x Python app, on branch ``python``, downloads). To look an
icon's character up, ``--find star`` lists every glyph with that word in its name.

The committed font was cut from Flet 1.1.2's copy; older clients ship another ligature table (``GSUB``), so their cut
differs. To check the script still makes the committed font, cut to a scratch path with ``--out`` and compare every
table but ``head`` (its save time) with fontTools: ``TTFont(a).getTableData(tag) == TTFont(b).getTableData(tag)``.
"""

# /// script
# requires-python = ">=3.12"
# dependencies = ["fonttools==4.69.1"]
# ///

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


def client_version(font: Path) -> tuple[int, ...]:
    """The version of the Flet client a font sits in (``flet-desktop-full-1.1.2`` is 1.1.2), compared as numbers."""
    folder = font.parents[4].name
    return tuple(int(part) for part in re.findall(r"\d+", folder))


def flet_copy() -> Path:
    """The Material Icons font of the newest Flet client on this PC."""
    found = sorted(
        Path.home().glob(".flet/client/*/flet/data/flutter_assets/fonts/MaterialIcons-Regular.otf"), key=client_version
    )
    if not found:
        raise SystemExit("no Flet client under ~/.flet: name the font file (see the top of this script)")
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


def cut(source: Path, out: Path = OUT) -> None:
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
    font.save(out)
    logger.info("%d icons, %d bytes: %s", len(codes), out.stat().st_size, out)


def find(source: Path, word: str) -> None:
    for code, name in sorted(unicode_map(TTFont(source), source).items()):
        if word in name:
            logger.info("%s => '\\u{%x}'", name, code)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("font", nargs="?", type=Path, help="MaterialIcons-Regular.otf")
    parser.add_argument("--find", metavar="WORD", help="list the glyphs whose name holds WORD")
    parser.add_argument("--out", type=Path, default=OUT, help="where to write the font (default: the committed one)")
    arguments = parser.parse_args()
    logging.basicConfig(level=logging.INFO, format="%(message)s")
    logging.getLogger("fontTools").setLevel(logging.WARNING)
    source = arguments.font or flet_copy()
    if arguments.find:
        find(source, arguments.find)
    else:
        cut(source, arguments.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
