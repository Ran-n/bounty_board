#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:44.342771
Revised: 2026/10/11 17:33:11.515823

The window's frame: it carries the app icon (taskbar and title bar), every rail destination opens its own tab (drawn,
selected and saved as the open tab), and "Check now" in the header runs a
check whose news reaches the tournament list, the alert channels and the
Alerts badge.
"""

import pytest

from bounty_board.ui.shell import TAB_IDS
from tests.desktop.app_data import wait_until
from tests.desktop.board import CHECK_NOW, CONTENT, Tournaments, changed, go, has_badge, selected_tab
from tests.desktop.world import NEW_TOURNAMENT, NEW_TOURNAMENT_FLAG

pytestmark = pytest.mark.desktop

DIFFERENT = 1.0
"""Share of the content area (%) that must differ for two tabs to count as drawn differently."""


def test_a_first_start_logs_no_errors(window, data):
    """Runs first in the module, right after launch: filling the world must not race the scheduler's lookups."""
    assert data.errors() == ""


@pytest.mark.parametrize("big", [True, False], ids=["taskbar", "title_bar"])
def test_the_window_carries_the_app_icon(idle, big):
    """Without one, Windows falls back to flet.exe's own icon on the taskbar and title bar."""
    assert idle.icon(big), "no icon set on the window"


@pytest.mark.parametrize("tab", TAB_IDS)
def test_each_rail_destination_opens_its_tab_and_saves_it(idle, data, tab):
    go(idle, tab)
    assert selected_tab(idle, idle.shot(settle=0)) == tab
    wait_until(lambda: data.view()["tab"] == tab, f"the open tab saved as {tab!r}")


def test_every_tab_draws_something_of_its_own(idle):
    shots = {}
    for tab in TAB_IDS:
        go(idle, tab)
        shots[tab] = idle.shot(settle=0.5)
    alike = [
        (a, b)
        for i, a in enumerate(TAB_IDS)
        for b in TAB_IDS[i + 1 :]
        if changed(idle, shots[a], shots[b], CONTENT) < DIFFERENT
    ]
    assert not alike, f"tabs drawn the same: {alike}"


def test_the_first_check_left_an_unread_alert_on_the_badge(idle, data):
    assert data.value("SELECT count(*) FROM notification WHERE read_at IS NULL") >= 1
    assert has_badge(idle, idle.shot(settle=0))


def test_check_now_finds_a_new_tournament_lists_it_and_alerts(idle, app, data):
    runs = data.value("SELECT count(*) FROM check_run")
    go(idle, "regionals")
    before = idle.shot(settle=0)
    (app.home / NEW_TOURNAMENT_FLAG).touch()

    idle.click(*CHECK_NOW)

    wait_until(lambda: data.value("SELECT count(*) FROM check_run WHERE ok") > runs, "a finished check")
    wait_until(
        lambda: any(NEW_TOURNAMENT in alert["body"] for alert in data.sent()), f"an alert naming {NEW_TOURNAMENT}"
    )
    assert data.value("SELECT count(*) FROM regional WHERE organizer = ?", NEW_TOURNAMENT) == 1
    wait_until(
        lambda: changed(idle, before, idle.shot(settle=0.3), Tournaments.COUNT) > 1.0, "the tournament count to change"
    )


def test_the_log_starts_with_the_run_header(window, data):
    log = data.log()
    assert "==== Bounty Board " in log and " started ====" in log
    header = log[log.index("==== Bounty Board ") :].splitlines()[:8]
    assert any(" flet " in line for line in header) and any("data folder" in line for line in header)
    assert "MainThread bounty_board.tests.harness" in log  # every line names its thread
