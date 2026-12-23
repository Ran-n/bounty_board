#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/21 21:25:05.743060
Revised: 2026/12/21 21:25:20.920389

The differential golden of batch H (``app/bounty-board``): what the Python app reads from the settings file of every
0.x since 0.15 (``crates/app/bounty-board/tests/handover/data/settings_<version>.json``, each written by its release's
own code: ``scripts/goldens/h_fixture.py``), so a person's settings come over to the Rust app as the Python app would
have kept them: every value, the newer fields at their defaults, and the text it saves them as.
"""

import json
from collections.abc import Callable
from pathlib import Path
from typing import Any

from bounty_board.domain.preferences import from_dict, to_dict

ROOT = Path(__file__).resolve().parent.parent.parent
FIXTURE = ROOT / "crates" / "app" / "bounty-board" / "tests" / "handover" / "data"


def settings_golden() -> dict[str, Any]:
    """Each version's file: its text, what it loads as, and the text that is saved again."""
    files = {
        path.stem.removeprefix("settings_"): path.read_text(encoding="utf-8")
        for path in sorted(FIXTURE.glob("settings_*.json"))
    }
    return {
        version: {
            "loaded": to_dict(from_dict(json.loads(text))),
            "written": json.dumps(to_dict(from_dict(json.loads(text))), indent=2),
        }
        for version, text in files.items()
    }


GOLDENS: dict[Path, Callable[[], Any]] = {
    Path("crates/app/bounty-board/goldens/handover_settings.json"): settings_golden,
}
