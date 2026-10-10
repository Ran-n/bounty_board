#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 01:54:49.167580
Revised: 2026/10/10 01:55:05.468118

The command that starts this app again: the built executable, or the
interpreter running the ``bounty_board`` module (``pythonw.exe`` when there is
one, so no console window opens).
"""

import sys
from pathlib import Path


def app_argv(*args: str) -> list[str]:
    """Start the app with ``args``."""
    if getattr(sys, "frozen", False):
        return [sys.executable, *args]
    exe = Path(sys.executable)
    windowless = exe.with_name("pythonw.exe")
    return [str(windowless if windowless.exists() else exe), "-m", "bounty_board", *args]
