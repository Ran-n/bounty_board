#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:44.190666
Revised: 2026/11/30 12:35:47.973126

What only the real mouse and keyboard can show: the window remembers where
it was dragged to by its title bar (Windows moves it, not the app), and
Ctrl+A in a field selects its text (Flutter reads Ctrl from the keyboard),
and the wheel scrolls (Flutter places it at the real cursor). These take over the cursor,
so they only run when asked for: ``pytest -m desktop_real``.
"""

import time

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import TITLE_BAR, Settings, Tournaments, changed, go, settled
from tests.desktop.real_input import CONTROL, RealInput
from tests.desktop.window import ENTER

pytestmark = pytest.mark.desktop_real

MOVED_BY = (80, 30)
WHEEL_SPOT = (640, 500)
MOVE_REPORTED = 1.5
"""Seconds for the window's "moved" (sent once a drag ends) to reach the app; closing sooner keeps the old place."""


@pytest.fixture
def real(idle):
    hand = RealInput(idle)
    hand.to_front()
    return hand


def test_ctrl_a_in_the_search_selects_it_for_replacing(app, data, real):
    window = app.window
    go(window, "regionals")
    real.click(*Tournaments.SEARCH)
    window.type("porto")
    real.chord(CONTROL, ord("A"))
    window.type("bordeaux")
    window.press(ENTER)
    wait_until(lambda: data.view()["regionals"]["query"] == "bordeaux", "the search replaced by the new text")


def test_the_wheel_scrolls_settings_to_its_last_section(app, real):
    window = app.window
    go(window, "settings")
    app.scroll("top")
    top = window.shot(settle=0.3)
    real.wheel(*WHEEL_SPOT, 60)
    # The settings cards look alike, so a scroll to the end changes only ~12% of the page.
    assert changed(window, top, settled(window)) > 5, "the settings page did not scroll"
    real.click(*Settings.TRAY_SWITCH)  # only where it is once scrolled to the end
    wait_until(lambda: app.data.settings()["close_to_tray"], "the tray switch, reached by the wheel")
    real.click(*Settings.TRAY_SWITCH)  # back off: the module's later tests quit by closing the window
    wait_until(lambda: not app.data.settings()["close_to_tray"], "the tray switch off again")


def test_the_window_comes_back_where_it_was_dragged(app, data, real):
    left, top, _, _ = app.window.rect()
    moved_to = (left + MOVED_BY[0], top + MOVED_BY[1])
    real.drag(TITLE_BAR, (TITLE_BAR[0] + MOVED_BY[0], TITLE_BAR[1] + MOVED_BY[1]))
    wait_until(lambda: app.window.rect()[:2] == moved_to, "the window to follow the drag")
    time.sleep(MOVE_REPORTED)

    window = app.restart()

    placement = data.view()["window"]
    assert (placement["left"], placement["top"]) == moved_to
    assert window.rect()[:2] == moved_to
