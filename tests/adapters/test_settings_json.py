#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:16.071185
Revised: 2026/11/15 00:18:09.989180
"""

import json
from pathlib import Path

import pytest

from bounty_board.adapters import settings_json
from bounty_board.adapters.settings_json import REPLACE_ATTEMPTS, JsonSettingsRepository
from bounty_board.i18n import t


def _save(path: Path, change) -> None:
    """Change the settings and wait until the writer has put them in the file."""
    repo = JsonSettingsRepository(path)
    repo.update(change)
    assert repo.flush()
    repo.close()


def test_defaults_when_file_missing(tmp_path):
    repo = JsonSettingsRepository(tmp_path / "settings.json")
    assert repo.current.regions == ["Europe"] and repo.load_error == ""


def test_update_persists_and_notifies(tmp_path):
    path = tmp_path / "settings.json"
    repo = JsonSettingsRepository(path)
    seen = []
    repo.subscribe(seen.append)

    def change(s):
        s.regions = ["Oceania"]
        s.email.sender = "me@x.test"

    repo.update(change)
    assert repo.flush()
    assert json.loads(path.read_text(encoding="utf-8"))["email"]["sender"] == "me@x.test"
    assert JsonSettingsRepository(path).current.regions == ["Oceania"]
    assert seen[0].regions == ["Oceania"]
    assert not (tmp_path / "settings.json.tmp").exists()


def test_update_works_on_a_copy(tmp_path):
    repo = JsonSettingsRepository(tmp_path / "settings.json")
    before = repo.current

    def change(s):
        s.regions.append("Oceania")

    repo.update(change)
    assert before.regions == ["Europe"]


def test_corrupt_file_is_moved_aside_and_reported(tmp_path):
    path = tmp_path / "settings.json"
    path.write_text("{not json", encoding="utf-8")
    repo = JsonSettingsRepository(path)
    assert repo.current.regions == ["Europe"]
    assert "reset" in repo.load_error
    assert (tmp_path / "settings.json.bad").read_text(encoding="utf-8") == "{not json"


@pytest.mark.regression
def test_a_corrupt_file_that_cannot_be_moved_still_starts_on_defaults(tmp_path, monkeypatch, caplog):
    """The move to .json.bad was unguarded: an OSError there (file locked) killed startup."""
    path = tmp_path / "settings.json"
    path.write_text("{not json", encoding="utf-8")

    def locked(self, target):
        raise PermissionError("in use")

    monkeypatch.setattr(Path, "replace", locked)
    repo = JsonSettingsRepository(path)
    assert repo.current.regions == ["Europe"]
    assert "could not be moved" in caplog.text and "in use" in caplog.text
    assert path.read_text(encoding="utf-8") == "{not json"
    assert repo.load_error == t("settings.reset_unmoved")  # told, as the next save replaces the file


def test_wrong_shape_is_reported(tmp_path):
    path = tmp_path / "settings.json"
    path.write_text('{"email": "nope"}', encoding="utf-8")
    assert JsonSettingsRepository(path).load_error


def test_file_with_utf8_bom_loads(tmp_path):
    path = tmp_path / "settings.json"
    path.write_bytes(b"\xef\xbb\xbf" + b'{"theme": "nord"}')
    repo = JsonSettingsRepository(path)
    assert repo.current.theme == "nord" and repo.load_error == ""


def test_view_state_survives_a_restart(tmp_path):
    path = tmp_path / "settings.json"

    def change(s):
        s.view.tab, s.view.regionals.query, s.view.window.width = "map", "utrecht", 1400.0

    _save(path, change)
    reloaded = JsonSettingsRepository(path).current.view
    assert (reloaded.tab, reloaded.regionals.query, reloaded.window.width) == ("map", "utrecht", 1400.0)


def test_the_chosen_browser_round_trips(tmp_path):
    path = tmp_path / "settings.json"
    _save(path, lambda s: setattr(s, "browser", "FIREFOX.EXE"))
    assert JsonSettingsRepository(path).current.browser == "FIREFOX.EXE"


def test_an_older_settings_file_without_a_browser_uses_the_default(tmp_path):
    path = tmp_path / "settings.json"
    path.write_text(json.dumps({"theme": "gruvbox"}), encoding="utf-8")
    repo = JsonSettingsRepository(path)
    assert repo.current.browser == "" and repo.load_error == ""


def test_an_older_settings_file_without_the_registered_filter_shows_every_event(tmp_path):
    path = tmp_path / "settings.json"
    path.write_text(json.dumps({"view": {"stores": {"query": "vigo"}}}), encoding="utf-8")
    stores = JsonSettingsRepository(path).current.view.stores
    assert (stores.query, stores.registered) == ("vigo", "")


def test_the_registered_filter_round_trips(tmp_path):
    path = tmp_path / "settings.json"
    _save(path, lambda s: setattr(s.view.stores, "registered", "*"))
    assert JsonSettingsRepository(path).current.view.stores.registered == "*"


def _locked_for(times, monkeypatch):
    monkeypatch.setattr(settings_json, "REPLACE_PAUSE", 0)
    real = Path.replace
    calls = []

    def replace(self, target):
        calls.append(target)
        if len(calls) <= times:
            raise PermissionError(5, "Access is denied")
        return real(self, target)

    monkeypatch.setattr(Path, "replace", replace)
    return calls


def test_a_briefly_locked_file_is_saved_on_a_retry(tmp_path, monkeypatch, caplog):
    path = tmp_path / "settings.json"
    calls = _locked_for(2, monkeypatch)
    with caplog.at_level("WARNING", logger="bounty_board.adapters.settings_json"):
        _save(path, lambda s: setattr(s, "theme", "nord"))
    assert len(calls) == 3 and json.loads(path.read_text(encoding="utf-8"))["theme"] == "nord"
    assert "is in use" in caplog.text


def test_a_file_locked_for_good_is_reported_to_the_failure_listeners(tmp_path, monkeypatch, caplog):
    """The change is made in memory; the write fails on the writer's thread and the listeners are told."""
    calls = _locked_for(99, monkeypatch)
    repo = JsonSettingsRepository(tmp_path / "settings.json")
    failures = []
    repo.subscribe_write_failed(failures.append)
    with caplog.at_level("ERROR", logger="bounty_board.adapters.settings_json"):
        assert repo.update(lambda s: setattr(s, "theme", "nord")).theme == "nord"
        assert repo.flush()
    assert len(calls) == REPLACE_ATTEMPTS and "stayed locked" in caplog.text
    [failure] = failures
    assert isinstance(failure, PermissionError)
    repo.close()


def test_settings_are_on_disk_before_they_replace_the_old_file(tmp_path, monkeypatch):
    """Without the flush a power cut after the swap could leave an empty settings file."""
    path = tmp_path / "settings.json"
    repo = JsonSettingsRepository(path)
    synced = []
    real_fsync = settings_json.os.fsync
    monkeypatch.setattr(
        settings_json.os,
        "fsync",
        lambda fd: (synced.append(path.exists() and "regions" in path.read_text()), real_fsync(fd)),
    )
    repo.update(lambda s: setattr(s, "regions", ["Oceania"]))
    assert repo.flush()
    assert synced == [False], "flushed once, before the new file took the old one's place"
    assert JsonSettingsRepository(path).current.regions == ["Oceania"]
