#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.333532
Revised: 2026/11/15 00:17:37.095289

``SettingsRepository`` persisted as JSON in the app data folder.

A change is applied in memory at once (so the window reads it straight away) and written by one background
thread, ``SettingsWriter``: a burst of changes becomes one write of the newest state, and the file is never written
on the thread that changed the setting (the UI's event loop). Writes are atomic (temp file + replace); a replace that
Windows refuses because another program has the file open at that instant is retried briefly. An unreadable file is
moved aside to ``settings.json.bad`` and defaults are used; ``load_error`` tells the UI so it can say so instead of
silently resetting (in the language in use when it is shown, which the settings themselves decide).
"""

import json
import logging
import os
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
WRITER_THREAD = "bounty-board-settings-writer"
CLOSE_TIMEOUT = 10.0
"""Seconds the writer may take to write what is pending at shutdown: a write takes milliseconds, a locked file
is retried for about half a second, so this only bounds a disk that has stopped answering."""


class SettingsWriter:
    """Writes settings to the file on one thread, in the order they were made. A change made while an earlier one
    waits replaces it: a burst of changes is one write of the newest state. A failed write is logged and handed to
    ``on_failed`` on the writer's thread; the next change is written as usual."""

    def __init__(self, write: Callable[[Settings], None], on_failed: Callable[[Exception], None]) -> None:
        self._write = write
        self._on_failed = on_failed
        self._cond = threading.Condition()
        self._pending: Settings | None = None
        self._busy = False
        """A write is under way: flushing waits for it as well as for what is pending."""
        self._closed = False
        self._thread: threading.Thread | None = None

    def submit(self, settings: Settings) -> None:
        """Queue ``settings`` for writing; after ``close`` it is written here, since nothing else will."""
        with self._cond:
            if not self._closed:
                self._pending = settings
                if self._thread is None:
                    self._thread = threading.Thread(target=self._run, name=WRITER_THREAD, daemon=True)
                    self._thread.start()
                self._cond.notify_all()
                return
        logger.warning("settings changed after the writer closed: writing them on this thread")
        self._store(settings)

    def flush(self, timeout: float) -> bool:
        """Wait until nothing is pending or being written; whether that happened within ``timeout`` seconds."""
        with self._cond:
            return self._cond.wait_for(lambda: self._pending is None and not self._busy, timeout)

    def close(self, timeout: float = CLOSE_TIMEOUT) -> None:
        """Write what is pending, then stop the thread; a thread that hangs is logged, not waited for forever."""
        with self._cond:
            self._closed = True
            self._cond.notify_all()
            thread = self._thread
        if thread is not None:
            thread.join(timeout)
            if thread.is_alive():
                logger.error("the settings writer did not finish within %s s: the last change may be lost", timeout)

    def _run(self) -> None:
        while True:
            with self._cond:
                while self._pending is None and not self._closed:
                    self._cond.wait()
                settings, self._pending = self._pending, None
                if settings is None:  # closed, and nothing is left to write
                    return
                self._busy = True
            try:
                self._store(settings)
            finally:
                with self._cond:
                    self._busy = False
                    self._cond.notify_all()

    def _store(self, settings: Settings) -> None:
        try:
            self._write(settings)
        except Exception as ex:  # noqa: BLE001 - reported to the user through ``on_failed``; the thread lives on
            if not isinstance(ex, OSError):
                logger.exception("saving the settings failed")
            else:
                logger.error("could not save the settings: %s", ex)
            self._on_failed(ex)
        else:
            logger.info("settings saved")


class JsonSettingsRepository:
    def __init__(self, path: Path) -> None:
        self._path = path
        self._lock = threading.Lock()
        self._listeners: list[Callable[[Settings], object]] = []
        self._failure_listeners: list[Callable[[Exception], None]] = []
        self._writer = SettingsWriter(self._write, self._failed)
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

    def subscribe(self, listener: Callable[[Settings], object]) -> None:
        self._listeners.append(listener)

    def subscribe_write_failed(self, listener: Callable[[Exception], None]) -> None:
        """Be told when a change could not be written to the file (called on the writer's thread)."""
        self._failure_listeners.append(listener)

    def update(self, change: Callable[[Settings], None]) -> Settings:
        """Apply ``change`` to a copy, make it the current settings, queue the write, then notify listeners. The
        write happens on the writer's thread (a failure goes to ``subscribe_write_failed``). Raises
        ``PermissionError`` while the file was locked at start-up: saving the defaults then would replace the user's
        settings."""
        if self._locked:
            raise PermissionError(t("settings.locked_save"))
        with self._lock:
            updated = from_dict(to_dict(self._settings))
            change(updated)
            self._settings = updated
            self._writer.submit(updated)
        for listener in self._listeners:
            try:
                listener(updated)
            except Exception:  # noqa: BLE001 - the change is made; one failing listener must not hide it or starve the rest
                logger.exception("a settings listener failed")
        return updated

    def flush(self, timeout: float = CLOSE_TIMEOUT) -> bool:
        """Wait until every change made so far is on disk (or ``timeout`` passes); whether it was."""
        return self._writer.flush(timeout)

    def close(self) -> None:
        """Write what is pending and stop the writer thread. Called once, at shutdown, after the last change."""
        self._writer.close()

    def _failed(self, ex: Exception) -> None:
        for listener in self._failure_listeners:
            try:
                listener(ex)
            except Exception:  # noqa: BLE001 - the write failed already; one listener failing must not starve the rest
                logger.exception("a settings write-failure listener failed")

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
        with tmp.open("w", encoding="utf-8") as f:
            f.write(json.dumps(to_dict(settings), indent=2))
            f.flush()
            os.fsync(f.fileno())  # on disk before the swap: a power cut must not leave an empty settings file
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
