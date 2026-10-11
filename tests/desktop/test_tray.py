#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:44.559420
Revised: 2026/10/11 15:48:21.615353

The tray icon, the header's Hide to tray button (hides the window whatever
the setting says) and "keep running in the tray": with the setting on, closing
the window hides it and the app keeps running; the tray's click brings it
back, its "Check now" runs a check and its "Quit" ends the app the clean way
(window state saved, scheduler and tray stopped).

The tests run in order on one window: each one starts where the last left it.
"""

import pytest

from bounty_board.i18n import t
from tests.desktop.app_data import wait_until
from tests.desktop.board import HIDE_TO_TRAY, Settings, go

pytestmark = pytest.mark.desktop


def test_the_hide_button_hides_the_window_with_the_tray_setting_off(idle, app, data):
    assert not data.settings().get("close_to_tray", False)
    idle.click(*HIDE_TO_TRAY)
    wait_until(lambda: not app.window.visible, "the window to hide")
    assert app.process.poll() is None, "the app quit instead of hiding"
    assert "window hidden to the tray" in data.log()
    app.tray.choose(t("tray.open"))
    wait_until(lambda: app.window.visible, "the window to come back")


def test_the_tray_setting_is_switched_on_from_settings(idle, app, data):
    go(idle, "settings")
    app.scroll("end")
    idle.click(*Settings.TRAY_SWITCH)
    wait_until(lambda: data.settings()["close_to_tray"], "close_to_tray saved as on")


def test_closing_the_window_hides_it_and_keeps_the_app_running(app):
    app.window.close()
    wait_until(lambda: not app.window.visible, "the window to hide")
    assert app.process.poll() is None, "the app quit instead of staying in the tray"
    assert "still running in the tray" in app.data.log()


def test_clicking_the_tray_icon_shows_the_window_again(app):
    app.tray.click()
    wait_until(lambda: app.window.visible, "the window to come back")


def test_the_tray_menu_offers_open_check_now_and_quit(app):
    labels = app.tray.menu()
    app.tray.close_menu()
    assert [label for label in labels if label] == [t("tray.open"), t("tray.check"), t("tray.quit")]


def test_check_now_in_the_tray_menu_runs_a_check(app, data):
    runs = data.value("SELECT count(*) FROM check_run")
    app.tray.choose(t("tray.check"))
    wait_until(lambda: data.value("SELECT count(*) FROM check_run WHERE ok") > runs, "a check from the tray")


def test_open_in_the_tray_menu_shows_a_hidden_window(app):
    app.window.close()
    wait_until(lambda: not app.window.visible, "the window to hide")
    app.tray.choose(t("tray.open"))
    wait_until(lambda: app.window.visible, "the window to come back")


def test_quit_in_the_tray_menu_ends_the_app_cleanly(app, data):
    app.tray.choose(t("tray.quit"))
    assert app.wait_for_exit() == 0
    log = data.log()
    for step in ("quit requested", "tray icon stopped", "scheduler stopped", "harness stopped"):
        assert step in log, f"shutdown step missing from the log: {step}"
    assert not app.window.exists
