#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:43.232609
Revised: 2026/10/11 17:33:11.432327

What the app under test has written to its data folder: ``settings.json``,
the SQLite database, the alerts ``tests.desktop.world`` records and the log.
Desktop tests click like a person and then read here what the click did.
"""

import json
import sqlite3
import time
from collections.abc import Callable
from pathlib import Path

from bounty_board.bootstrap.logging_setup import ERRORS_LOG
from tests.desktop.world import SENT_FILE


class AppData:
    def __init__(self, home: Path) -> None:
        self.home = home

    def settings(self) -> dict:
        return json.loads((self.home / "settings.json").read_text(encoding="utf-8"))

    def view(self) -> dict:
        """The saved view state: open tab, every tab's filters, window placement."""
        return self.settings()["view"]

    def rows(self, sql: str, *args) -> list[tuple]:
        with sqlite3.connect(self.home / "bounty_board.db") as db:
            return db.execute(sql, args).fetchall()

    def value(self, sql: str, *args):
        (row,) = self.rows(sql, *args)
        (value,) = row
        return value

    def sent(self) -> list[dict]:
        """Alerts delivered so far, oldest first."""
        file = self.home / SENT_FILE
        if not file.exists():
            return []
        return [json.loads(line) for line in file.read_text(encoding="utf-8").splitlines()]

    def log(self) -> str:
        return (self.home / "logs" / "bounty_board.log").read_text(encoding="utf-8")

    def errors(self) -> str:
        """The errors-only log; empty (or not written yet) when nothing has gone wrong."""
        file = self.home / "logs" / ERRORS_LOG
        return file.read_text(encoding="utf-8") if file.exists() else ""


def wait_until[T](probe: Callable[[], T], what: str, timeout: float = 6.0) -> T:
    """Poll ``probe`` until it returns something truthy; fail with ``what`` if it never does."""
    deadline = time.monotonic() + timeout
    while True:
        result = probe()
        if result:
            return result
        if time.monotonic() > deadline:
            raise AssertionError(f"timed out after {timeout:.0f}s waiting for {what} (last: {result!r})")
        time.sleep(0.2)
