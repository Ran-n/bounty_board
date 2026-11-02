#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.333532
Revised: 2026/11/02 08:40:58.694032

``SettingsRepository`` persisted as JSON in the app data folder.

Writes are atomic (temp file + replace); a replace that Windows refuses
because another program has the file open at that instant is retried briefly. An unreadable file is moved aside to
``settings.json.bad`` and defaults are used; ``load_error`` tells the UI so it
can say so instead of silently resetting (in the language in use when it is
shown, which the settings themselves decide).
"""

import json
import logging
import threading
import time
from collections.abc import Callable
from datetime import datetime
from pathlib import Path

from bounty_board.domain.preferences import Settings, from_dict, to_dict
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.adapters.settings_json")

REPLACE_ATTEMPTS = 5
REPLACE_PAUSE = 0.05
"""Seconds before the first retry (then twice, three times… as long): an antivirus scan, the search indexer
or an editor reading the file holds it for a moment, and Windows refuses to replace an open file."""


class JsonSettingsRepository:
    def __init__(self, path: Path) -> None:
        self._path = path
        self._lock = threading.Lock()
        self._listeners: list[Callable[[Settings], None]] = []
        self._backup = ""
        """Name the unreadable file was moved to; empty when it loaded fine."""
        self._unmoved = False
        """The file was unreadable and couldn't be moved aside either."""
        self._locked = False
        """The file stayed locked at start-up: defaults are used and nothing is written over it this run."""
        self._settings = self._load()

    @property
    def current(self) -> Settings:
        return self._settings

    @property
    def load_error(self) -> str:
        if self._locked:
            return t("settings.locked")
        if self._unmoved:
            return t("settings.reset_unmoved")
        return t("settings.reset", backup=self._backup) if self._backup else ""

    def subscribe(self, listener: Callable[[Settings], None]) -> None:
        self._listeners.append(listener)

    def update(self, change: Callable[[Settings], None]) -> Settings:
        """Apply ``change`` to a copy, persist it, then notify listeners. Raises ``PermissionError`` while the
        file was locked at start-up: saving the defaults then would replace the user's settings."""
        if self._locked:
            raise PermissionError(t("settings.locked_save"))
        with self._lock:
            updated = from_dict(to_dict(self._settings))
            change(updated)
            self._write(updated)
            self._settings = updated
        logger.info("settings saved")
        for listener in self._listeners:
            try:
                listener(updated)
            except Exception:  # noqa: BLE001 - the save succeeded; one failing listener must not hide it or starve the rest
                logger.exception("a settings listener failed")
        return updated

    def _load(self) -> Settings:
        if not self._path.exists():
            logger.info("no settings file yet, using defaults")
            return Settings()
        try:
            # utf-8-sig: hand edits in Notepad or PowerShell 5.1 often add a BOM
            return from_dict(json.loads(self._read()))
        except PermissionError as ex:
            if not self._path.is_dir():  # busy, not broken (Windows also refuses to read a folder this way)
                logger.error(
                    "settings file %s is locked (%s); using defaults and saving nothing this run", self._path, ex
                )
                self._locked = True
                return Settings()
            return self._set_aside(ex)
        except (OSError, ValueError, TypeError) as ex:
            return self._set_aside(ex)

    def _set_aside(self, ex: Exception) -> Settings:
        """Move the unreadable file aside (or note that it couldn't be) and start on defaults."""
        backup = self._backup_path()
        logger.error("settings file %s is unreadable (%s); moved to %s, using defaults", self._path, ex, backup)
        try:
            self._path.replace(backup)
        except OSError as move_error:  # locked or read-only: start on defaults rather than not at all
            logger.error(
                "settings file %s could not be moved to %s (%s); using defaults", self._path, backup, move_error
            )
            self._unmoved = True
            return Settings()
        self._backup = backup.name
        return Settings()

    def _read(self) -> str:
        """The file's text. A sharing violation (``PermissionError``: an antivirus scan, an editor) is retried
        briefly, then raised with the file left where it is: it is not unreadable, only busy."""
        attempt = 0
        while True:  # ends by returning or by raising on the last attempt
            attempt += 1
            try:
                return self._path.read_text(encoding="utf-8-sig")
            except PermissionError as ex:
                if attempt == REPLACE_ATTEMPTS:
                    raise
                logger.warning("settings file %s is in use (%s); trying again", self._path, ex)
                time.sleep(REPLACE_PAUSE * attempt)

    def _backup_path(self) -> Path:
        """``settings.json.bad``, or a timestamped name when an earlier bad file is still there (it may be the
        only copy of the user's settings)."""
        backup = self._path.with_suffix(".json.bad")
        if backup.exists():
            stamp = datetime.now().strftime("%Y%m%d-%H%M%S-%f")
            backup = self._path.with_suffix(f".{stamp}.json.bad")
        return backup

    def _write(self, settings: Settings) -> None:
        tmp = self._path.with_suffix(".json.tmp")
        tmp.write_text(json.dumps(to_dict(settings), indent=2), encoding="utf-8")
        attempt = 0
        while True:  # ends by returning or by raising on the last attempt
            attempt += 1
            try:
                tmp.replace(self._path)
                return
            except PermissionError as ex:  # someone has the file open this instant: Windows refuses the swap
                if attempt == REPLACE_ATTEMPTS:
                    logger.error("settings file %s stayed locked through %d attempts: %s", self._path, attempt, ex)
                    raise
                logger.warning("settings file %s is in use (%s); trying again", self._path, ex)
                time.sleep(REPLACE_PAUSE * attempt)
