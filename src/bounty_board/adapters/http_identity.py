#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 16:10:29.176766
Revised: 2026/11/11 17:09:33.849357

How the app introduces itself (User-Agent) to the sites it fetches from, in one place.
"""

import logging

from bounty_board.adapters.windows.packaged import PACKAGE, app_version

logger = logging.getLogger("bounty_board.adapters.http_identity")


def _version() -> str:
    version = app_version()
    if version is None:
        logger.warning("no version found for %s: it shows as unknown in the User-Agent", PACKAGE)
        return "unknown"
    return version


APP_VERSION = _version()
"""The installed or built version, as the licence server is told it."""

USER_AGENT = "Mozilla/5.0 (bounty_board; event watcher)"
"""How the app introduces itself to the official site and the picture hosts."""

GEOCODER_USER_AGENT = f"bounty_board/{APP_VERSION} (event watcher; ran.hash@proton.me)"
"""Nominatim's usage policy wants the app and a contact in the User-Agent, so the geocoder says more."""

LICENCE_USER_AGENT = f"bounty_board/{APP_VERSION}"
"""How the app introduces itself to its licence server."""

BROWSER_USER_AGENT = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36"
)
"""Organizers' ticket shops turn away unknown visitors, so reading their pages looks like an ordinary browser."""
