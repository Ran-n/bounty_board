#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:16.071185
Revised: 2026/10/10 00:27:08.817282
"""

import json

from bounty_board.adapters.settings_json import JsonSettingsRepository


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

    JsonSettingsRepository(path).update(change)
    reloaded = JsonSettingsRepository(path).current.view
    assert (reloaded.tab, reloaded.regionals.query, reloaded.window.width) == ("map", "utrecht", 1400.0)


def test_the_chosen_browser_round_trips(tmp_path):
    path = tmp_path / "settings.json"
    JsonSettingsRepository(path).update(lambda s: setattr(s, "browser", "FIREFOX.EXE"))
    assert JsonSettingsRepository(path).current.browser == "FIREFOX.EXE"


def test_an_older_settings_file_without_a_browser_uses_the_default(tmp_path):
    path = tmp_path / "settings.json"
    path.write_text(json.dumps({"theme": "gruvbox"}), encoding="utf-8")
    repo = JsonSettingsRepository(path)
    assert repo.current.browser == "" and repo.load_error == ""
