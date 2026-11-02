#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 16:10:29.176766
Revised: 2026/11/02 08:40:57.491543

How the app introduces itself (User-Agent) to the sites it fetches from, in one place.
"""

import importlib.metadata
import logging

logger = logging.getLogger("bounty_board.adapters.http_identity")

PACKAGE = "bounty-board"


def _version() -> str:
    try:
        return importlib.metadata.version(PACKAGE)
    except importlib.metadata.PackageNotFoundError:
        logger.warning("no installed metadata for %s: its version shows as unknown in the User-Agent", PACKAGE)
        return "unknown"


USER_AGENT = "Mozilla/5.0 (bounty_board; event watcher)"
"""How the app introduces itself to the official site and the picture hosts."""

GEOCODER_USER_AGENT = f"bounty_board/{_version()} (event watcher; ran.hash@proton.me)"
"""Nominatim's usage policy wants the app and a contact in the User-Agent, so the geocoder says more."""

BROWSER_USER_AGENT = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36"
)
"""Organizers' ticket shops turn away unknown visitors, so reading their pages looks like an ordinary browser."""
