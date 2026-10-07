#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 14:30:45.221041
Revised: 2026/10/07 14:42:44.840868

Country flags (40 px wide PNGs from flagcdn.com, public domain) bundled with
the app, because Windows draws flag emoji as letters. Subdivision flags
flagcdn lacks are named by their ISO 3166-2 code (``es-ga.png``, Galicia,
from Wikimedia Commons, public domain).
"""

import logging
from functools import cache
from importlib import resources

logger = logging.getLogger("bounty_board.ui.flags")

_DIR = resources.files("bounty_board.ui") / "_flags"


@cache
def flag(code: str) -> bytes | None:
    """PNG bytes of the flag for ISO country ``code`` (any case); ``None`` when there is none."""
    if not code:
        return None
    try:
        return (_DIR / f"{code.lower()}.png").read_bytes()
    except FileNotFoundError:
        logger.warning("no flag image for %r", code)
        return None
