#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/15 10:22:54.302601
Revised: 2026/12/15 10:34:30.135985

The differential goldens of the Rust rewrite (docs/rust-rewrite.md, "Tests"): what the Python app computes,
written as JSON beside the Rust crate that must compute the same, as ``crates/<group>/<crate>/goldens/<name>.json``.
The Rust tests compare their own output with these files, so a hand-ported rule or parser can't drift silently.

Each golden is one function below, registered in ``GOLDENS``; phase 2 adds the parsers' and the rules'. Run it
from the repo root after any change to the Python code a golden reads:

    uv run python scripts/rust_goldens.py           # write every golden
    uv run python scripts/rust_goldens.py --check   # exit 1 when a written golden is out of date
"""

import argparse
import json
import logging
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Any

from bounty_board.ui import themes

logger = logging.getLogger("bounty_board.scripts.rust_goldens")

ROOT = Path(__file__).resolve().parent.parent
ROLES = ("new", "changed", "soon", "info", "removed", "danger", "accent")


def _palette(palette: themes.Palette | None) -> dict[str, Any] | None:
    if palette is None:
        return None
    fields = ("bg", "surface", "surface_high", "outline", "fg", "fg_dim", "primary")
    colours = ("red", "orange", "yellow", "green", "aqua", "blue", "purple", "gray")
    out: dict[str, Any] = {name: getattr(palette, name) for name in fields + colours}
    out["dark"] = palette.dark
    out["primary_soft"] = palette.primary_soft
    out["tint"] = {role: palette.tint(role) for role in ROLES}
    out["ink"] = {role: palette.ink(role) for role in ROLES}
    out["on"] = {role: palette.on(palette.role(role)) for role in ROLES}
    return out


def themes_golden() -> dict[str, Any]:
    """Every theme with its palettes and the colours derived from them (tints, badge text, text on fills)."""
    return {
        "default": themes.DEFAULT_THEME,
        "renamed": dict(themes.RENAMED),
        "themes": [
            {"id": t.id, "name": t.name, "note": t.note, "dark": _palette(t.dark), "light": _palette(t.light)}
            for t in themes.THEMES.values()
        ],
    }


GOLDENS: dict[Path, Callable[[], Any]] = {
    Path("crates/ui/shared/goldens/themes.json"): themes_golden,
}


def render(value: Any) -> str:
    return json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True) + "\n"


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Write or check the differential goldens of the Rust rewrite.")
    parser.add_argument("--check", action="store_true", help="report goldens that are out of date; write nothing")
    check = parser.parse_args(argv).check
    stale = []
    for relative, build in GOLDENS.items():
        path, text = ROOT / relative, render(build())
        if check:
            if not path.is_file() or path.read_text(encoding="utf-8") != text:
                stale.append(relative)
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")
        logger.info("wrote %s", relative.as_posix())
    for relative in stale:
        logger.error("out of date: %s", relative.as_posix())
    return 1 if stale else 0


if __name__ == "__main__":
    logging.basicConfig(level=logging.INFO, format="%(levelname)s %(message)s")
    sys.exit(main(sys.argv[1:]))
