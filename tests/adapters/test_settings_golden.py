#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 16:31:19.204574
Revised: 2026/11/15 21:50:48.636902

``settings.json`` outlives app versions: the current format is pinned by a checked-in golden file built from a
fixed ``Settings``, and files written by 0.12.0 (before the open panels and the map camera were remembered) and
0.13.0 (before the Map's list of venues at one spot was remembered), 0.16.1 (before the update check's
settings) and 0.18.0 (before the store event types known were saved) still load, their values kept and the newer
fields at their defaults.

A deliberate format change rewrites ``golden/settings_current.json`` with ``BOUNTY_BOARD_UPDATE_GOLDEN=1``;
review the diff, and add a golden file for the released version it replaces when that one isn't kept yet.
"""

import json
import os
from pathlib import Path

from bounty_board.adapters.settings_json import JsonSettingsRepository
from bounty_board.domain.preferences import Settings, to_dict
from bounty_board.domain.store_event_kinds import ALL_STORE_EVENT_KINDS

GOLDEN = Path(__file__).parent / "golden"
CURRENT = GOLDEN / "settings_current.json"


def _fixed() -> Settings:
    """Hand-picked values in every part of the file, the newest fields included."""
    s = Settings(regions=["Europe", "Asia"], remind_days_before=7, language="es", close_to_tray=True)
    s.view.tab = "map"
    s.view.regionals.expanded = [3]
    s.view.regionals.prizes_open = [3, 4]
    s.view.stores.open_details = [41, 42]
    s.view.stores.history_open = [41]
    s.view.products.picked_picture = "https://example.test/products/op18-2.webp"
    s.view.map.center_latitude, s.view.map.center_longitude, s.view.map.zoom = 41.15, -8.61, 9.5
    s.view.map.selected = 3
    s.view.map.shared_events, s.view.map.shared_stores = [3, 5], [41]
    s.view.alerts.open = [7]
    s.updates.check, s.updates.skipped = False, "0.17.0"
    return s


def _text(settings: Settings) -> str:
    return json.dumps(to_dict(settings), indent=2) + "\n"


def test_the_saved_format_is_the_golden_one():
    if os.environ.get("BOUNTY_BOARD_UPDATE_GOLDEN") == "1":
        CURRENT.write_text(_text(_fixed()), encoding="utf-8")
    assert _text(_fixed()) == CURRENT.read_text(encoding="utf-8")


def test_the_golden_file_loads_back_into_the_same_settings(tmp_path):
    path = tmp_path / "settings.json"
    path.write_bytes(CURRENT.read_bytes())
    repo = JsonSettingsRepository(path)
    assert repo.current == _fixed() and repo.load_error == ""


def test_what_the_repository_writes_is_the_golden_format(tmp_path):
    repo = JsonSettingsRepository(tmp_path / "settings.json")
    fixed = _fixed()
    repo.update(lambda s: [setattr(s, f, getattr(fixed, f)) for f in Settings.__slots__])
    assert repo.flush()
    assert json.loads((tmp_path / "settings.json").read_text(encoding="utf-8")) == json.loads(
        CURRENT.read_text("utf-8")
    )


def test_a_file_written_by_0_12_0_keeps_its_values_and_defaults_the_rest(tmp_path):
    path = tmp_path / "settings.json"
    path.write_bytes((GOLDEN / "settings_0.12.0.json").read_bytes())
    repo = JsonSettingsRepository(path)
    s = repo.current
    assert repo.load_error == ""
    assert (s.regions, s.remind_days_before, s.language, s.close_to_tray) == (["Europe", "Asia"], 7, "es", True)
    assert s.view.tab == "stores" and s.view.stores.open_details == [41, 42]
    assert s.view.regionals.expanded == [] and s.view.alerts.open == [] and s.view.map.zoom is None


def test_a_file_written_by_0_13_0_keeps_its_values_and_defaults_the_rest(tmp_path):
    path = tmp_path / "settings.json"
    path.write_bytes((GOLDEN / "settings_0.13.0.json").read_bytes())
    repo = JsonSettingsRepository(path)
    s = repo.current
    assert repo.load_error == ""
    assert s.view.map.selected == 3 and s.view.map.zoom == 9.5 and s.view.alerts.open == [7]
    assert s.view.map.shared_events == [] and s.view.map.shared_stores == []


def test_a_file_written_by_0_16_1_checks_for_updates_and_skips_nothing(tmp_path):
    path = tmp_path / "settings.json"
    path.write_bytes((GOLDEN / "settings_0.16.1.json").read_bytes())
    repo = JsonSettingsRepository(path)
    s = repo.current
    assert repo.load_error == "" and s.view.tab == "map" and s.view.alerts.open == [7]
    assert s.updates.check is True and s.updates.skipped == ""


def test_a_file_written_by_0_18_0_alerts_for_heroines_battle_as_it_did_under_other(tmp_path):
    path = tmp_path / "settings.json"
    path.write_bytes((GOLDEN / "settings_0.18.0.json").read_bytes())
    repo = JsonSettingsRepository(path)
    s = repo.current
    assert repo.load_error == "" and s.language == "es" and s.updates.skipped == "0.17.0"
    assert "Heroines Battle" in s.stores.alert_kinds and s.stores.kind_alerts("Heroines Battle")
    assert s.stores.known_kinds == list(ALL_STORE_EVENT_KINDS)
