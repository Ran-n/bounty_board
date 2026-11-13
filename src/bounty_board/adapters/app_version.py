#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:05:33.942347
Revised: 2026/11/13 14:04:26.676906

The running app's version as text, and any installed package's, in one place: the User-Agents, the run header,
the licence server and the update check all read it here, so a missing version shows as ``unknown`` the same
way everywhere (and is logged).
"""

import importlib.metadata
import logging

from bounty_board.adapters.windows import packaged

logger = logging.getLogger("bounty_board.adapters.app_version")

UNKNOWN = "unknown"


def app_version() -> str:
    """The installed package's version, else the built executable's; ``unknown`` (logged) when neither says."""
    version = packaged.app_version()
    if version is None:
        logger.warning("no version found for %s: it shows as %s", packaged.PACKAGE, UNKNOWN)
        return UNKNOWN
    return version


def package_version(package: str) -> str:
    """An installed package's version (Flet's, for the run header); ``unknown`` (logged) without its metadata."""
    try:
        return importlib.metadata.version(package)
    except importlib.metadata.PackageNotFoundError:
        logger.warning("no installed metadata for %s: its version shows as %s", package, UNKNOWN)
        return UNKNOWN
