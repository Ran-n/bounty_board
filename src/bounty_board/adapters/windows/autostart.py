#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.960807
Revised: 2026/10/04 16:55:59.941093

``Autostart`` through the per-user Run key (no admin rights needed).
"""

import logging
import sys
from pathlib import Path

logger = logging.getLogger("bounty_board.adapters.windows.autostart")

RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
VALUE_NAME = "BountyBoard"


def launch_command() -> str:
    """Command that starts the app hidden in the tray, without a console window."""
    if getattr(sys, "frozen", False):
        return f'"{sys.executable}" --minimized'
    exe = Path(sys.executable)
    windowless = exe.with_name("pythonw.exe")
    return f'"{windowless if windowless.exists() else exe}" -m bounty_board --minimized'


class RegistryAutostart:
    def __init__(self, registry=None, command: str | None = None) -> None:
        if registry is None:
            import winreg as registry  # Windows-only module, imported only when used
        self._reg = registry
        self._command = command or launch_command()

    def is_enabled(self) -> bool:
        try:
            with self._reg.OpenKey(self._reg.HKEY_CURRENT_USER, RUN_KEY) as key:
                value, _ = self._reg.QueryValueEx(key, VALUE_NAME)
        except FileNotFoundError:
            return False
        return value == self._command

    def enable(self) -> None:
        with self._reg.OpenKey(self._reg.HKEY_CURRENT_USER, RUN_KEY, 0, self._reg.KEY_SET_VALUE) as key:
            self._reg.SetValueEx(key, VALUE_NAME, 0, self._reg.REG_SZ, self._command)
        logger.info("start at logon enabled: %s", self._command)

    def disable(self) -> None:
        try:
            with self._reg.OpenKey(self._reg.HKEY_CURRENT_USER, RUN_KEY, 0, self._reg.KEY_SET_VALUE) as key:
                self._reg.DeleteValue(key, VALUE_NAME)
        except FileNotFoundError:
            logger.debug("start at logon was not registered")
            return
        logger.info("start at logon disabled")
