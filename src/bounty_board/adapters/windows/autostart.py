#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.960807
Revised: 2026/11/15 00:17:39.735299

``Autostart`` through the per-user Run key (no admin rights needed).
"""

import logging
from pathlib import Path

from bounty_board.adapters.windows.packaged import MINIMIZED_ENV, host_executable, python_launcher
from bounty_board.adapters.windows.self_launch import app_argv

logger = logging.getLogger("bounty_board.adapters.windows.autostart")

RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
VALUE_NAME = "BountyBoard"


def launch_command() -> str:
    """Command that starts the app hidden in the tray, without a console window."""
    host = host_executable()
    if host is not None:
        return packaged_launch_command(host)
    exe, *args = app_argv("--minimized")
    return " ".join([f'"{exe}"', *args])  # the shape older versions saved, so they still count as enabled


def packaged_launch_command(host: Path) -> str:
    """The built executable reads arguments as a Flet server's address, so the shipped interpreter starts it
    with ``MINIMIZED_ENV`` set instead of ``--minimized``."""
    code = f"import os,subprocess;os.environ['{MINIMIZED_ENV}']='1';subprocess.Popen([{_literal(host)}])"
    return f'"{python_launcher(host)}" -c "{code}"'


def _literal(path: Path) -> str:
    """``path`` as a Python string literal for the launcher's code: raw (the shape already saved in Run keys),
    escaped only when an apostrophe (as in ``O'Brien``) would end a raw one."""
    text = str(path)
    if "'" not in text:
        return f"r'{text}'"
    escaped = text.replace("\\", "\\\\").replace("'", "\\'")
    return f"'{escaped}'"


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
