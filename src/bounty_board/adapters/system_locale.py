#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 10:03:57.951993
Revised: 2026/10/07 10:03:57.951993

The operating system's display language, as a locale tag ("es_ES").

Windows: the user's UI language (what Windows itself is shown in), which can
differ from the regional format settings. Elsewhere: the process locale, then
the usual environment variables.
"""

import ctypes
import locale
import logging
import os
import sys

logger = logging.getLogger("bounty_board.adapters.system_locale")


def system_locale_tag() -> str:
    """Locale tag of the system's language, or ``""`` when it can't be told."""
    if sys.platform == "win32":
        try:
            lcid = ctypes.windll.kernel32.GetUserDefaultUILanguage()
        except (AttributeError, OSError) as ex:
            logger.warning("could not read the Windows display language: %s", ex)
        else:
            tag = locale.windows_locale.get(lcid)
            if tag:
                return tag
            logger.warning("unknown Windows display language id %#06x", lcid)
    tag = locale.getlocale()[0]
    if tag:
        return tag
    for name in ("LC_ALL", "LC_MESSAGES", "LANG"):
        if os.environ.get(name):
            return os.environ[name]
    logger.warning("system language unknown; using the default")
    return ""
