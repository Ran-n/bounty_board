#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:43.980323
Revised: 2026/10/11 15:48:21.430203

What the window remembers between runs: closing it quits the app the clean
way, and the next start opens on the same tab with the same filters.
(Where the window was dragged to needs a real drag: ``test_real_input``.)
"""

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import Products, Settings, Stores, Tournaments, changed, go, rest, selected_tab
from tests.desktop.window import ENTER

pytestmark = pytest.mark.desktop


def test_the_open_tab_and_every_tabs_filters_survive_a_restart(idle, app, data):
    go(idle, "regionals")
    idle.click(*Tournaments.SEARCH)
    idle.type("porto")
    idle.press(ENTER)
    go(idle, "stores")
    idle.click(*Stores.SHOW_PAST)
    go(idle, "products")
    idle.click(*Products.UPCOMING)
    go(idle, "regionals")
    filtered = idle.shot(settle=0.3)
    go(idle, "events")

    window = app.restart()

    view = data.view()
    assert view["tab"] == "events"
    assert view["regionals"]["query"] == "porto"
    assert view["stores"]["show_past"] is True
    assert view["products"]["upcoming_only"] is True
    rest(window)
    assert selected_tab(window, window.shot(settle=0.3)) == "events"
    go(window, "regionals")
    assert changed(window, filtered, window.shot(settle=0.3), Tournaments.COUNT) < 1.0, "the search was not applied"


def test_the_detailed_log_switch_survives_a_restart(idle, app, data):
    go(idle, "settings")
    app.scroll("end")
    idle.click(*Settings.DEBUG_LOG_SWITCH)
    wait_until(lambda: data.settings()["debug_log"], "debug_log saved as on")
    before = data.log().count("detailed log on")
    app.restart()
    assert data.settings()["debug_log"] is True
    wait_until(lambda: data.log().count("detailed log on") > before, "detail switched on again at start")


def test_closing_the_window_quits_cleanly(app, data):
    app.window.close()
    assert app.wait_for_exit() == 0
    log = data.log()
    for step in ("quit requested", "tray icon stopped", "scheduler stopped", "harness stopped"):
        assert step in log, f"shutdown step missing from the log: {step}"
    wait_until(lambda: not app.window.exists, "the window to go away")
