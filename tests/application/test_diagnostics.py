#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:13.624090
Revised: 2026/11/15 00:18:13.846634

The diagnostics zip, on a real SQLite database: logs, about.txt and masked
settings only, no rows of personal data, and one unreadable log never loses
the rest.
"""

import json
import zipfile
from pathlib import Path

import pytest

from bounty_board.application.diagnostics import MASKED, Diagnostics, masked_settings
from bounty_board.application.players import Players
from bounty_board.domain.preferences import Settings

HEADER = ["==== Bounty Board 9.9.9 started ====", "flet 0.85.3"]


@pytest.fixture
def log_dir(tmp_path) -> Path:
    folder = tmp_path / "logs"
    folder.mkdir()
    (folder / "bounty_board.log").write_text("main line\n", encoding="utf-8")
    (folder / "bounty_board.log.1").write_text("older line\n", encoding="utf-8")
    (folder / "bounty_board-errors.log").write_text("an error\n", encoding="utf-8")
    (folder / "sign-in-window.log").write_text("window line\n", encoding="utf-8")
    return folder


@pytest.fixture
def diagnostics(settings, uow, log_dir) -> Diagnostics:
    return Diagnostics(settings, uow, log_dir, lambda: HEADER)


def _personal(s: Settings) -> None:
    s.email.sender, s.email.recipient, s.telegram.chat_id = "me@example.com", "you@example.com", "12345"
    s.home.label, s.home.latitude, s.home.longitude = "Rúa do Príncipe, Vigo", 42.23, -8.72
    s.view.map.center_latitude, s.view.map.center_longitude = 42.2, -8.7


def _zip(path: Path) -> dict[str, bytes]:
    with zipfile.ZipFile(path) as archive:
        return {name: archive.read(name) for name in archive.namelist()}


def test_zip_holds_logs_about_and_masked_settings_only(diagnostics, log_dir, tmp_path, caplog):
    target = tmp_path / "out.zip"
    with caplog.at_level("INFO", logger="bounty_board.application.diagnostics"):
        result = diagnostics.build(target)
    names = set(_zip(target))
    assert names == {
        "logs/bounty_board.log",
        "logs/bounty_board.log.1",
        "logs/bounty_board-errors.log",
        "logs/sign-in-window.log",
        "about.txt",
        "settings.json",
    }
    assert (result.files, result.skipped) == (6, ()) and result.size == target.stat().st_size
    assert _zip(target)["logs/bounty_board.log"] == (log_dir / "bounty_board.log").read_bytes()  # as it is
    assert f"diagnostics saved to {target} (6 files," in caplog.text


@pytest.mark.parametrize("path", MASKED)
def test_personal_settings_are_masked(path):
    filled = Settings()
    _personal(filled)
    for settings, expected in ((filled, "<set>"), (Settings(), "<empty>")):
        data = masked_settings(settings)
        for part in path.split("."):
            data = data[part]
        assert data == expected


def test_masked_settings_in_the_zip(diagnostics, settings, tmp_path):
    settings.update(_personal)
    target = tmp_path / "out.zip"
    diagnostics.build(target)
    saved = json.loads(_zip(target)["settings.json"])
    assert saved["email"]["sender"] == "<set>" and saved["home"]["latitude"] == "<set>"
    assert saved["email"]["smtp_host"] == "smtp.gmail.com"  # the shape and the rest stay
    raw = _zip(target)["settings.json"].decode()
    assert "me@example.com" not in raw and "Vigo" not in raw and "42.23" not in raw


def test_database_is_not_included(diagnostics, tmp_path):
    (tmp_path / "bounty_board.db").write_bytes(b"SQLite format 3")
    target = tmp_path / "out.zip"
    diagnostics.build(target)
    assert not any(name.endswith(".db") for name in _zip(target))


def test_about_has_counts_and_no_rows(diagnostics, uow, clock, tmp_path):
    players = Players(uow, clock)
    ana = players.add()
    players.set_field(ana.id, "first_name", "Anaïs")
    players.set_field(ana.id, "email", "anais@example.com")
    target = tmp_path / "out.zip"
    diagnostics.build(target)
    about = _zip(target)["about.txt"].decode()
    assert about.startswith(HEADER[0]) and "players 1" in about and "unread alerts 0" in about
    assert "theme gruvbox" in about and "debug_log False" in about
    every_file = b"".join(_zip(target).values()).decode("utf-8")
    assert "Anaïs" not in every_file and "anais@example.com" not in every_file


def test_an_unreadable_log_is_skipped_and_noted(diagnostics, log_dir, tmp_path, monkeypatch, caplog):
    locked = log_dir / "bounty_board.log.1"
    real = Path.read_bytes

    def read_bytes(self):
        if self == locked:
            raise PermissionError("in use")
        return real(self)

    monkeypatch.setattr(Path, "read_bytes", read_bytes)
    target = tmp_path / "out.zip"
    with caplog.at_level("WARNING", logger="bounty_board.application.diagnostics"):
        result = diagnostics.build(target)
    assert result.skipped == ("bounty_board.log.1",) and "logs/bounty_board.log" in _zip(target)
    assert "bounty_board.log.1: could not be read (in use)" in _zip(target)["about.txt"].decode()
    assert "could not be read" in caplog.text


def test_unwritable_target_raises_oserror(diagnostics, tmp_path):
    with pytest.raises(OSError):
        diagnostics.build(tmp_path / "no such folder" / "out.zip")


def test_missing_logs_folder_still_builds(settings, uow, tmp_path):
    target = tmp_path / "out.zip"
    Diagnostics(settings, uow, tmp_path / "nowhere", lambda: HEADER).build(target)
    assert set(_zip(target)) == {"about.txt", "settings.json"}
