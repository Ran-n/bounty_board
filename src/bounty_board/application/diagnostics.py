#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:13.225799
Revised: 2026/11/15 00:17:43.297389

Save diagnostics: one zip to attach to a problem report, holding the log
files as they are, ``about.txt`` (the run header, a few settings and how much
data the app holds, as counts) and ``settings.json`` with personal values
masked. The database is left out (it holds players' names, emails, phones and
dates of birth), and secrets live in the OS credential store, never in a file
read here.
"""

import json
import logging
import zipfile
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.domain.preferences import Settings, to_dict

logger = logging.getLogger("bounty_board.application.diagnostics")

MASKED = (
    "email.sender",
    "email.recipient",
    "telegram.chat_id",
    "home.label",
    "home.latitude",
    "home.longitude",
    "view.map.center_latitude",  # the map is usually left centred near home
    "view.map.center_longitude",
)
"""Settings that say who or where the user is: shown only as ``<set>`` or ``<empty>``."""
SET, EMPTY = "<set>", "<empty>"
LOGS_FOLDER = "logs"
ABOUT = "about.txt"
SETTINGS = "settings.json"


@dataclass(frozen=True, slots=True)
class DiagnosticsResult:
    target: Path
    files: int
    """Files in the zip."""
    size: int
    """The zip's size in bytes."""
    skipped: tuple[str, ...]
    """Log files that couldn't be read (each also noted in ``about.txt``)."""


def masked_settings(settings: Settings) -> dict[str, Any]:
    """The settings as saved, with every ``MASKED`` value replaced by ``<set>`` or ``<empty>``."""
    data = to_dict(settings)
    for path in MASKED:
        *parents, name = path.split(".")
        target = data
        for parent in parents:
            target = target[parent]
        target[name] = SET if target[name] not in ("", None) else EMPTY
    return data


class Diagnostics:
    def __init__(
        self,
        settings: SettingsRepository,
        uow: UnitOfWorkFactory,
        log_dir: Path,
        header: Callable[[], list[str]],
    ) -> None:
        self._settings = settings
        self._uow = uow
        self._log_dir = log_dir
        self._header = header

    def build(self, target: Path) -> DiagnosticsResult:
        """Write the zip to ``target``; raises ``OSError`` when it can't be written."""
        logs, skipped = self._read_logs()
        current = self._settings.current
        with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as archive:
            for name, data in logs:
                archive.writestr(f"{LOGS_FOLDER}/{name}", data)
            archive.writestr(ABOUT, self._about(current, skipped))
            archive.writestr(SETTINGS, json.dumps(masked_settings(current), indent=2))
        result = DiagnosticsResult(target, len(logs) + 2, target.stat().st_size, tuple(name for name, _ in skipped))
        logger.info(
            "diagnostics saved to %s (%d files, %d KB)", target, result.files, max(1, round(result.size / 1024))
        )
        return result

    def _read_logs(self) -> tuple[list[tuple[str, bytes]], list[tuple[str, str]]]:
        """Every file in the logs folder, read whole now; one that can't be read is skipped, not fatal."""
        read: list[tuple[str, bytes]] = []
        skipped: list[tuple[str, str]] = []
        files = sorted(p for p in self._log_dir.iterdir() if p.is_file()) if self._log_dir.is_dir() else []
        for path in files:
            try:
                read.append((path.name, path.read_bytes()))
            except OSError as ex:
                logger.warning("diagnostics: %s could not be read (%s); left out", path.name, ex)
                skipped.append((path.name, str(ex)))
        return read, skipped

    def _about(self, settings: Settings, skipped: list[tuple[str, str]]) -> str:
        with self._uow() as u:
            counts = u.stats.counts()
        lines = [
            *self._header(),
            "",
            f"theme {settings.theme}",
            f"language {settings.language or 'system'}",
            f"debug_log {settings.debug_log}",
            "",
            f"tournaments {counts.tournaments}",
            f"store events {counts.store_events}",
            f"products {counts.products}",
            f"players {counts.players}",
            f"unread alerts {counts.unread_alerts}",
        ]
        if skipped:
            lines += ["", *(f"{name}: could not be read ({error})" for name, error in skipped)]
        return "\n".join(lines) + "\n"
