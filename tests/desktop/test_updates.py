#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:21:56.037979
Revised: 2026/11/13 14:04:27.885763

The new-version notice in the real window, run from source (the world's feed offers ``UPDATE_VERSION``): the
header says so, a real posted click opens Settings at Updates, Skip this version hides the notice for good
(a restart included), and the header with the notice looks as reviewed, in the dark and the light theme.
"""

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.baseline import assert_matches, matches
from tests.desktop.board import Settings as SettingsTab
from tests.desktop.board import background, go, is_accent, rest, selected_tab
from tests.desktop.conftest import Harness
from tests.desktop.world import UPDATE_ENV, UPDATE_VERSION

pytestmark = pytest.mark.desktop

NOTICE = (535, 64)
NOTICE_BOX = (450, 52, 620, 76)
"""The header's "Version 99.0.0 is out", left of the check status."""
HEADER = (130, 40, 1170, 90)


@pytest.fixture(scope="module")
def app(home):
    harness = Harness(home, {UPDATE_ENV: "1"})
    harness.launch()
    try:
        yield harness
    finally:
        harness.stop()


def notice_shown(window) -> bool:
    return window.shot(settle=0.3).count(window.box(*NOTICE_BOX), is_accent) > 40


def test_the_header_says_the_new_version_is_out(idle, data):
    wait_until(lambda: notice_shown(idle), "the new-version notice in the header")
    assert f"version {UPDATE_VERSION} is out" in data.log()


def test_the_header_with_the_notice_looks_as_reviewed_in_the_dark_theme(idle):
    go(idle, "regionals")
    wait_until(lambda: notice_shown(idle), "the notice")
    rest(idle)
    name = "update_notice_dark"
    wait_until(lambda: matches(idle, idle.shot(settle=0.3), HEADER, name), "the Tournaments header drawn")
    assert_matches(idle, idle.shot(settle=0), HEADER, name)


def test_clicking_the_notice_opens_settings_at_updates(idle, data):
    go(idle, "regionals")
    idle.click(*NOTICE)
    rest(idle)
    wait_until(lambda: selected_tab(idle, idle.shot(settle=0.3)) == "settings", "the Settings tab drawn as open")
    wait_until(lambda: data.view()["tab"] == "settings", "the Settings tab saved as open")
    wait_until(
        lambda: idle.shot(settle=0.3).count(idle.box(*SettingsTab.UPDATES_RESULT), is_accent) > 40,
        "the Updates section's accent result line in view",
    )


def test_skip_hides_the_notice_and_it_stays_hidden_after_a_restart(idle, app, data):
    go(idle, "settings")
    app.scroll("end")
    idle.click(*SettingsTab.SKIP)
    wait_until(lambda: data.settings()["updates"]["skipped"] == UPDATE_VERSION, "the version saved as skipped")
    wait_until(lambda: not notice_shown(idle), "the notice gone")
    window = app.restart()
    rest(window)
    window.shot(settle=2.0)
    assert data.settings()["updates"]["skipped"] == UPDATE_VERSION
    assert not notice_shown(window), "the skipped version came back after a restart"


def test_dont_skip_brings_it_back(app, data):
    window = app.window
    go(window, "settings")
    app.scroll("end")
    window.click(*SettingsTab.SKIP)  # Don't skip sits where Skip this version was
    wait_until(lambda: data.settings()["updates"]["skipped"] == "", "the skip cleared")
    wait_until(lambda: notice_shown(window), "the notice back")


def test_the_header_with_the_notice_looks_as_reviewed_in_the_light_theme(app, data):
    window = app.window
    go(window, "settings")
    app.scroll("end")
    app.scroll(f"up:{SettingsTab.ABOVE_UPDATES}")
    window.click(*SettingsTab.GRUVBOX_LIGHT)
    wait_until(lambda: data.settings()["theme"] == "gruvbox_light", "the light theme saved")
    rest(window)
    wait_until(lambda: sum(background(window, window.shot(settle=0.3))) > 500, "the window redrawn light")
    go(window, "regionals")
    rest(window)
    name = "update_notice_light"
    wait_until(lambda: matches(window, window.shot(settle=0.3), HEADER, name), "the Tournaments header drawn")
    assert_matches(window, window.shot(settle=0), HEADER, name)
