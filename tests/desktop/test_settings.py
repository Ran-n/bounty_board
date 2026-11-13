#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:44.269302
Revised: 2026/11/13 14:04:26.219934

The Settings tab: each kind of control saves as it is changed (a region
chip, a switch, the home's Clear and Pick on map, the Detailed log switch),
a theme card recolours the whole window,
and the language menu relabels it, the tray menu included.
"""

import pytest

from bounty_board import i18n
from tests.desktop.app_data import wait_until
from tests.desktop.board import Settings, background, changed, go, rest

pytestmark = pytest.mark.desktop

RAIL: tuple[int, int, int, int] = (8, 30, 108, 560)
"""The rail's labels."""
MAP_EMPTY_SPOT = (700, 600)
"""Open sea on the Map tab's opening view, away from every pin and button."""


@pytest.fixture
def tab(idle, app):
    go(idle, "settings")
    app.scroll("top")
    return idle


@pytest.fixture
def bottom(idle, app):
    go(idle, "settings")
    app.scroll("end")
    return idle


@pytest.fixture
def appearance(bottom, app):
    """Settings with Appearance (language, themes) in view, just above System and Updates."""
    app.scroll(f"up:{Settings.ABOVE_UPDATES}")
    return bottom


def test_a_followed_region_chip_is_saved(tab, data):
    tab.click(*Settings.NORTH_AMERICA_TOP)
    wait_until(lambda: "North America" in data.settings()["regions"], "North America followed")
    tab.click(*Settings.NORTH_AMERICA_TOP)
    wait_until(lambda: "North America" not in data.settings()["regions"], "North America no longer followed")


def test_the_store_lookup_switch_is_saved(tab, data):
    tab.click(*Settings.STORE_LOOKUP_TOP)
    wait_until(lambda: not data.settings()["stores"]["enabled"], "store lookups saved as off")
    tab.click(*Settings.STORE_LOOKUP_TOP)
    wait_until(lambda: data.settings()["stores"]["enabled"], "store lookups saved as on")


def test_clearing_home_is_saved(tab, data):
    tab.click(*Settings.HOME_CLEAR_TOP)
    wait_until(lambda: data.settings()["home"]["latitude"] is None, "the home location cleared")


def test_pick_on_map_opens_the_map_and_a_click_sets_home(tab, data):
    tab.click(*Settings.HOME_PICK_TOP)
    wait_until(lambda: data.view()["tab"] == "map", "the Map tab opened")
    tab.shot(settle=0.8)
    tab.click(*MAP_EMPTY_SPOT)
    wait_until(lambda: data.settings()["home"]["label"].startswith("Map point"), "home picked on the map")
    assert "home pick on the map started" in data.log()


def test_the_detailed_log_switch_is_saved(bottom, data):
    bottom.click(*Settings.DEBUG_LOG_SWITCH)
    wait_until(lambda: data.settings()["debug_log"], "debug_log saved as on")
    wait_until(lambda: "detailed log on" in data.log(), "the switch marked in the log")
    bottom.click(*Settings.DEBUG_LOG_SWITCH)
    wait_until(lambda: not data.settings()["debug_log"], "debug_log saved as off")


def test_the_logs_buttons_are_in_the_system_section(bottom):
    shot = bottom.shot(settle=0)
    page = background(bottom, shot)
    for x, y in (Settings.OPEN_LOGS, Settings.SAVE_DIAGNOSTICS):
        label = bottom.box(x - 60, y - 8, x + 60, y + 8)
        assert shot.count(label, lambda c: sum(abs(a - b) for a, b in zip(c, page, strict=True)) > 60) > 40


def test_the_start_at_logon_switch_is_saved(bottom, data):
    bottom.click(*Settings.LOGON_SWITCH)
    wait_until(lambda: data.settings()["start_at_logon"], "start at logon saved as on")
    bottom.click(*Settings.LOGON_SWITCH)
    wait_until(lambda: not data.settings()["start_at_logon"], "start at logon saved as off")


def test_a_theme_card_recolours_the_window(appearance, app, data):
    bottom = appearance
    dark = background(bottom, bottom.shot(settle=0))
    bottom.click(*Settings.GRUVBOX_LIGHT)
    wait_until(lambda: data.settings()["theme"] == "gruvbox_light", "the light theme saved")
    rest(bottom)
    wait_until(lambda: _lighter(background(bottom, bottom.shot(settle=0.3)), dark), "a light background")

    app.scroll("end")  # the tab was rebuilt in the new colours, back at the top
    app.scroll(f"up:{Settings.ABOVE_UPDATES}")
    bottom.click(*Settings.DRACULA)
    wait_until(lambda: data.settings()["theme"] == "dracula", "Dracula saved")
    rest(bottom)
    wait_until(lambda: sum(background(bottom, bottom.shot(settle=0.3))) < 250, "a dark background again")


def test_the_language_menu_relabels_the_window_and_the_tray(appearance, app, data):
    bottom = appearance
    english = bottom.shot(settle=0)
    bottom.click(*Settings.LANGUAGE)
    bottom.shot(settle=0.6)
    bottom.click(*Settings.SPANISH)
    wait_until(lambda: data.settings()["language"] == "es", "Spanish saved")
    rest(bottom)
    wait_until(lambda: changed(bottom, english, bottom.shot(settle=0.3), RAIL) > 2, "the rail relabelled")
    i18n.choose("es")
    try:
        labels = app.tray.menu()
        app.tray.close_menu()
        assert i18n.t("tray.quit") in labels, f"the tray menu is not in Spanish: {labels}"
    finally:
        i18n.choose("en")


def _lighter(colour: tuple[int, int, int], than: tuple[int, int, int]) -> bool:
    return sum(colour) > sum(than) + 300
