#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/30 12:15:11.062377
Revised: 2026/11/30 12:15:11.062377

A start-up failure said in a Windows message box.

The packaged app has no console: an error before the window opens only reached
the log, so the app seemed to do nothing at all. The box is the one thing that
can still show it, since Flet isn't running yet (or any more).
"""

import ctypes
import logging

logger = logging.getLogger("bounty_board.adapters.windows.startup_error")

TITLE = "Bounty Board"
MB_ICONERROR = 0x10
MB_SETFOREGROUND = 0x10000


def show(text: str) -> None:
    """Show ``text`` in an error box and wait until it is closed; a system without one logs that instead."""
    try:
        ctypes.windll.user32.MessageBoxW(None, text, TITLE, MB_ICONERROR | MB_SETFOREGROUND)
    except (AttributeError, OSError) as ex:  # not Windows, or user32 unavailable
        logger.error("the start-up error could not be shown (%s): %s", ex, text)
