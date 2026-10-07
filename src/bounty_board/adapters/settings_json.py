#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.333532
Revised: 2026/10/07 10:03:58.237477

``SettingsRepository`` persisted as JSON in the app data folder.

Writes are atomic (temp file + replace). An unreadable file is moved aside to
``settings.json.bad`` and defaults are used; ``load_error`` tells the UI so it
can say so instead of silently resetting (in the language in use when it is
shown, which the settings themselves decide).
"""

import json
import logging
import threading
from collections.abc import Callable
from pathlib import Path

from bounty_board.domain.preferences import Settings, from_dict, to_dict
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.adapters.settings_json")


class JsonSettingsRepository:
    def __init__(self, path: Path) -> None:
        self._path = path
        self._lock = threading.Lock()
        self._listeners: list[Callable[[Settings], None]] = []
        self._backup = ""
        """Name the unreadable file was moved to; empty when it loaded fine."""
        self._settings = self._load()

    @property
    def current(self) -> Settings:
        return self._settings

    @property
    def load_error(self) -> str:
        return t("settings.reset", backup=self._backup) if self._backup else ""

    def subscribe(self, listener: Callable[[Settings], None]) -> None:
        self._listeners.append(listener)

    def update(self, change: Callable[[Settings], None]) -> Settings:
        """Apply ``change`` to a copy, persist it, then notify listeners."""
        with self._lock:
            updated = from_dict(to_dict(self._settings))
            change(updated)
            self._write(updated)
            self._settings = updated
        logger.info("settings saved")
        for listener in self._listeners:
            listener(updated)
        return updated

    def _load(self) -> Settings:
        if not self._path.exists():
            logger.info("no settings file yet, using defaults")
            return Settings()
        try:
            # utf-8-sig: hand edits in Notepad or PowerShell 5.1 often add a BOM
            return from_dict(json.loads(self._path.read_text(encoding="utf-8-sig")))
        except (OSError, ValueError, TypeError) as ex:
            backup = self._path.with_suffix(".json.bad")
            logger.error("settings file %s is unreadable (%s); moved to %s, using defaults", self._path, ex, backup)
            self._path.replace(backup)
            self._backup = backup.name
            return Settings()

    def _write(self, settings: Settings) -> None:
        tmp = self._path.with_suffix(".json.tmp")
        tmp.write_text(json.dumps(to_dict(settings), indent=2), encoding="utf-8")
        tmp.replace(self._path)
