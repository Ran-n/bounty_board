#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/20 15:59:26.533762
Revised: 2026/12/23 03:49:02.759585

The Credits page of the Rust app: every library that goes into it, with its licences' texts, as
``crates/ui/settings/assets/credits.json``. Run it from the repo root after a change of the dependencies (a test of
``ui/settings`` compares the file with ``cargo tree``); it needs only Python 3.12's standard library:

    cargo install cargo-about --locked    # once
    python scripts/rust_credits.py        # or: uv run scripts/rust_credits.py

It reads the crates already downloaded and goes nowhere. A licence ``scripts/rust_credits.toml`` doesn't list stops it.
"""

# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///

import json
import logging
import subprocess
import sys
import tempfile
from pathlib import Path

logger = logging.getLogger("bounty_board.scripts.rust_credits")

ROOT = Path(__file__).resolve().parent.parent
SETTINGS = ROOT / "scripts" / "rust_credits.toml"
OUT = ROOT / "crates" / "ui" / "settings" / "assets" / "credits.json"
FONT_LICENCE = ROOT / "crates" / "ui" / "shared" / "assets" / "fonts" / "LICENSE.txt"


def about() -> dict:
    """What cargo-about finds, by licence text."""
    with tempfile.TemporaryDirectory() as folder:
        found = Path(folder) / "about.json"
        command = ["cargo", "about", "generate", "--offline", "--workspace", "--format", "json", "-c", str(SETTINGS)]
        done = subprocess.run([*command, "-o", str(found)], cwd=ROOT, check=False)
        if done.returncode:
            raise SystemExit(f"cargo about failed ({done.returncode}): see above")
        return json.loads(found.read_text(encoding="utf-8"))


def credits_of(found: dict) -> dict:
    """The libraries by name and version, each with its licences; texts are kept once. Nothing of this PC goes in."""
    texts: dict[str, int] = {}
    libraries: dict[tuple[str, str], list[dict]] = {}
    for licence in found["licenses"]:
        text = "\n".join(line.rstrip() for line in licence["text"].strip().splitlines())
        at = texts.setdefault(text, len(texts))
        for user in licence["used_by"]:
            crate = user["crate"]
            of = libraries.setdefault((crate["name"], crate["version"]), [])
            of.append({"name": licence["name"], "text": at})
    font = FONT_LICENCE.read_text(encoding="utf-8").strip()
    return {
        "font": texts.setdefault(font, len(texts)),
        "libraries": [
            {"name": name, "version": version, "licences": licences}
            for (name, version), licences in sorted(libraries.items())
        ],
        "texts": list(texts),
    }


def main() -> int:
    logging.basicConfig(level=logging.INFO, format="%(message)s")
    written = credits_of(about())
    OUT.write_text(json.dumps(written, ensure_ascii=False, indent=1) + "\n", encoding="utf-8", newline="\n")
    size = OUT.stat().st_size
    logger.info("%d libraries, %d texts, %d bytes", len(written["libraries"]), len(written["texts"]), size)
    return 0


if __name__ == "__main__":
    sys.exit(main())
