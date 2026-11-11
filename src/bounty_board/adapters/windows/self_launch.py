#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 01:54:49.167580
Revised: 2026/11/11 17:09:34.676297

The command that starts this app again: the interpreter running the
``bounty_board`` module, ``pythonw.exe`` when there is one so no console window
opens. In the packaged app that is the one shipped beside the executable, which
itself takes no arguments (``adapters.windows.packaged``).
"""

import sys
from pathlib import Path

from bounty_board.adapters.windows.packaged import host_executable, python_launcher


def app_argv(*args: str) -> list[str]:
    """Start the app with ``args``."""
    host = host_executable()
    if host is not None:
        return [str(python_launcher(host)), "-m", "bounty_board", *args]
    exe = Path(sys.executable)
    windowless = exe.with_name("pythonw.exe")
    return [str(windowless if windowless.exists() else exe), "-m", "bounty_board", *args]
