#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.587052
Revised: 2026/10/04 16:56:01.779435

Use case: the "start at logon" preference, kept in sync with the OS.
"""

import logging

from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.system import Autostart

logger = logging.getLogger("bounty_board.application.startup")


class StartAtLogon:
    def __init__(self, autostart: Autostart, settings: SettingsRepository) -> None:
        self._autostart = autostart
        self._settings = settings

    def set(self, enabled: bool) -> None:
        if enabled:
            self._autostart.enable()
        else:
            self._autostart.disable()

        def change(s):
            s.start_at_logon = enabled

        self._settings.update(change)

    def sync(self) -> None:
        """Re-register when the setting is on but the OS entry is missing or stale (e.g. the app moved)."""
        wanted = self._settings.current.start_at_logon
        if wanted and not self._autostart.is_enabled():
            logger.info("start at logon entry missing or stale; re-registering")
            self._autostart.enable()
        elif not wanted and self._autostart.is_enabled():
            self._autostart.disable()
