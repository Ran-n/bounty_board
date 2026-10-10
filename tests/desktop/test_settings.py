#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:44.269302
Revised: 2026/10/10 14:08:44.269302

The Settings tab: each kind of control saves as it is changed (a region
chip, a switch, the home's Clear), a theme card recolours the whole window,
and the language menu relabels it, the tray menu included.
"""

import pytest

from bounty_board import i18n
from tests.desktop.app_data import wait_until
from tests.desktop.board import Settings, background, changed, go, rest

pytestmark = pytest.mark.desktop

RAIL: tuple[int, int, int, int] = (8, 30, 108, 560)
"""The rail's labels."""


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


def test_the_start_at_logon_switch_is_saved(bottom, data):
    bottom.click(*Settings.LOGON_SWITCH)
    wait_until(lambda: data.settings()["start_at_logon"], "start at logon saved as on")
    bottom.click(*Settings.LOGON_SWITCH)
    wait_until(lambda: not data.settings()["start_at_logon"], "start at logon saved as off")


def test_a_theme_card_recolours_the_window(bottom, app, data):
    dark = background(bottom, bottom.shot(settle=0))
    bottom.click(*Settings.GRUVBOX_LIGHT)
    wait_until(lambda: data.settings()["theme"] == "gruvbox_light", "the light theme saved")
    rest(bottom)
    wait_until(lambda: _lighter(background(bottom, bottom.shot(settle=0.3)), dark), "a light background")

    app.scroll("end")  # the tab was rebuilt in the new colours, back at the top
    bottom.click(*Settings.DRACULA)
    wait_until(lambda: data.settings()["theme"] == "dracula", "Dracula saved")
    rest(bottom)
    wait_until(lambda: sum(background(bottom, bottom.shot(settle=0.3))) < 250, "a dark background again")


def test_the_language_menu_relabels_the_window_and_the_tray(bottom, app, data):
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
