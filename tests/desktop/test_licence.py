#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/11 09:19:00.185767
Revised: 2026/11/11 09:19:00.185767

The licence screen in the real window: a first start on a computer without a licence opens on it instead of
the tabs and checks nothing; a malformed key is refused in place; the right key, typed and sent with Enter,
opens the tabs and lets the first check run.
"""

import pytest

from bounty_board.ui.shell import TAB_IDS
from tests.desktop.app_data import wait_until
from tests.desktop.board import changed, rest, selected_tab
from tests.desktop.conftest import Harness
from tests.desktop.window import ENTER
from tests.desktop.world import UNLICENSED_ENV
from tests.licence_fakes import KEY

pytestmark = pytest.mark.desktop

MESSAGE = (300, 330, 990, 420)
"""Where the licence screen's message sits, above the key field (in a 1200×900 window at 100 %)."""
CARD = (360, 255, 820, 590)
"""The licence screen's card, centred in the window."""


@pytest.fixture(scope="module")
def app(home):
    harness = Harness(home, {UNLICENSED_ENV: "1"})
    harness.launch()
    try:
        yield harness
    finally:
        harness.stop()


def test_the_window_opens_on_the_licence_screen_and_checks_nothing(window, data):
    wait_until(lambda: "licensed=False" in data.log(), "the window to say it is not licensed")
    assert data.value("SELECT count(*) FROM check_run") == 0
    assert data.errors() == ""


def test_a_malformed_key_is_refused_in_place(window, data):
    rest(window)
    before = window.shot(settle=0.3)
    window.type("BRN-12")
    window.press(ENTER)
    after = window.shot(settle=0.6)
    assert changed(window, before, after, MESSAGE) > 0.5, "no refusal shown above the field"
    assert "licence activation" not in data.log(), "a malformed key never goes to the server"
    window.clear_field(10)


def test_the_right_key_opens_the_tabs_and_the_first_check_runs(window, data):
    locked = window.shot(settle=0.3)
    window.type(KEY)
    window.press(ENTER)
    wait_until(lambda: "licensed: opening the tabs" in data.log(), "the key to be activated")
    rest(window)
    unlocked = window.shot(settle=1.0)
    assert changed(window, locked, unlocked, CARD) > 5, "the licence card is still drawn"
    assert selected_tab(window, unlocked) in TAB_IDS, "no rail drawn"
    wait_until(lambda: data.value("SELECT count(*) FROM check_run") >= 1, "the first check to run")
    assert data.errors() == ""
