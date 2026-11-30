#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 16:10:29.176766
Revised: 2026/11/15 00:17:35.078365

How the app introduces itself (User-Agent) to the sites it fetches from, in one place.
"""

from bounty_board.adapters.app_version import app_version

APP_VERSION = app_version()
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
