#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:22.249016
Revised: 2026/11/15 00:18:10.334783

``JsonSettingsRepository``: a busy file, repeated bad files, failing listeners.
"""

import logging
from pathlib import Path

import pytest

from bounty_board.adapters import settings_json
from bounty_board.adapters.settings_json import JsonSettingsRepository
from bounty_board.domain.preferences import Settings
from bounty_board.i18n import t

LOGGER = "bounty_board.adapters.settings_json"


@pytest.mark.regression
def test_a_busy_settings_file_is_not_moved_aside_and_the_app_still_starts(tmp_path, monkeypatch, caplog):
    """Any OSError on read, a sharing violation included, sent a good file to .json.bad and reset the settings;
    then a file still locked after the retries stopped the app from starting at all, with no message."""
    path = tmp_path / "settings.json"
    path.write_text('{"theme": "nord"}', encoding="utf-8")
    monkeypatch.setattr(settings_json, "REPLACE_PAUSE", 0)

    def busy(self, *args, **kwargs):
        raise PermissionError(13, "sharing violation")

    with monkeypatch.context() as patch:
        patch.setattr(Path, "read_text", busy)
        with caplog.at_level(logging.WARNING, logger=LOGGER):
            repo = JsonSettingsRepository(path)
    assert repo.current == Settings() and repo.load_error == t("settings.locked")
    assert path.read_text(encoding="utf-8") == '{"theme": "nord"}' and not (tmp_path / "settings.json.bad").exists()
    assert any(r.levelno == logging.ERROR and "is locked" in r.getMessage() for r in caplog.records)


def test_settings_loaded_while_the_file_was_locked_are_never_saved_over_it(tmp_path, monkeypatch):
    path = tmp_path / "settings.json"
    path.write_text('{"theme": "nord"}', encoding="utf-8")
    monkeypatch.setattr(settings_json, "REPLACE_PAUSE", 0)
    with monkeypatch.context() as patch:
        patch.setattr(Path, "read_text", lambda self, *a, **k: (_ for _ in ()).throw(PermissionError(13, "busy")))
        repo = JsonSettingsRepository(path)
    heard = []
    repo.subscribe(heard.append)
    with pytest.raises(PermissionError, match=t("settings.locked_save")):
        repo.update(lambda s: setattr(s, "theme", "dracula"))
    assert path.read_text(encoding="utf-8") == '{"theme": "nord"}' and heard == [] and repo.current == Settings()


def test_a_settings_path_that_is_a_folder_is_set_aside_as_unreadable(tmp_path, monkeypatch):
    """Windows refuses to read a folder with PermissionError: that is a broken file, not a busy one."""
    path = tmp_path / "settings.json"
    path.mkdir()
    monkeypatch.setattr(settings_json, "REPLACE_PAUSE", 0)
    monkeypatch.setattr(Path, "read_text", lambda self, *a, **k: (_ for _ in ()).throw(PermissionError(13, "dir")))
    repo = JsonSettingsRepository(path)
    assert (tmp_path / "settings.json.bad").is_dir() and "settings.json.bad" in repo.load_error


def test_a_briefly_busy_settings_file_loads_on_a_retry(tmp_path, monkeypatch):
    path = tmp_path / "settings.json"
    path.write_text('{"theme": "nord"}', encoding="utf-8")
    monkeypatch.setattr(settings_json, "REPLACE_PAUSE", 0)
    real, calls = Path.read_text, []

    def flaky(self, *args, **kwargs):
        calls.append(1)
        if len(calls) < 3:
            raise PermissionError(13, "sharing violation")
        return real(self, *args, **kwargs)

    monkeypatch.setattr(Path, "read_text", flaky)
    assert JsonSettingsRepository(path).current.theme == "nord" and len(calls) == 3


@pytest.mark.regression
def test_a_later_bad_file_does_not_overwrite_an_earlier_backup(tmp_path):
    """Every corrupt file went to the same settings.json.bad, replacing the previous backup."""
    path = tmp_path / "settings.json"
    path.write_text("{first", encoding="utf-8")
    JsonSettingsRepository(path)
    path.write_text("{second", encoding="utf-8")
    repo = JsonSettingsRepository(path)
    assert (tmp_path / "settings.json.bad").read_text(encoding="utf-8") == "{first"
    [other] = [p for p in tmp_path.glob("*.json.bad") if p.name != "settings.json.bad"]
    assert other.read_text(encoding="utf-8") == "{second" and other.name in repo.load_error


@pytest.mark.regression
def test_a_failing_listener_neither_fails_the_save_nor_starves_the_rest(tmp_path, caplog):
    """A listener raising made update() raise after the file was written, and skipped the listeners after it."""
    path = tmp_path / "settings.json"
    repo = JsonSettingsRepository(path)
    seen = []

    def broken(settings):
        raise RuntimeError("boom")

    repo.subscribe(broken)
    repo.subscribe(seen.append)
    with caplog.at_level(logging.ERROR, logger=LOGGER):
        updated = repo.update(lambda s: setattr(s, "theme", "nord"))
    assert updated.theme == "nord" and seen == [updated]
    assert repo.flush()
    repo.close()
    assert JsonSettingsRepository(path).current.theme == "nord"
    [record] = caplog.records
    assert record.exc_info is not None and record.name == LOGGER
