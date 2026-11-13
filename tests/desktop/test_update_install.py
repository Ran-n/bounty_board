#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:21:56.122155
Revised: 2026/11/13 14:04:27.786895

Installing a new version in the real window, in a world where the app counts as packaged (``INSTALL_ENV``): the
header offers Install, a real posted click downloads it (the fake download holds at 50% until
``DOWNLOAD_FLAG`` exists), the header then offers Restart to update, and that click starts the helper
(recorded in ``HELPER_FILE``) and quits the clean way. The downloading and ready headers look as reviewed.
"""

import json

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.baseline import assert_matches, matches
from tests.desktop.board import is_accent, rest
from tests.desktop.conftest import Harness
from tests.desktop.world import DOWNLOAD_FLAG, HELPER_FILE, INSTALL_ENV, UPDATE_ENV, UPDATE_VERSION

pytestmark = pytest.mark.desktop

NOTICE = (560, 64)
"""Inside the header's button whatever it says (Install, Downloading…, Restart to update)."""
NOTICE_BOX = (450, 52, 620, 76)
HEADER = (130, 40, 1170, 90)


@pytest.fixture(scope="module")
def app(home):
    harness = Harness(home, {UPDATE_ENV: "1", INSTALL_ENV: "1"})
    harness.launch()
    try:
        yield harness
    finally:
        harness.stop()


def settled_header(window, name):
    rest(window)
    wait_until(lambda: matches(window, window.shot(settle=0.3), HEADER, name), f"the header as in {name}")
    assert_matches(window, window.shot(settle=0), HEADER, name)


def test_the_header_offers_install(idle):
    wait_until(lambda: idle.shot(settle=0.3).count(idle.box(*NOTICE_BOX), is_accent) > 40, "the Install button")
    settled_header(idle, "update_install")


def test_install_downloads_with_progress_then_offers_restart(idle, app, data):
    idle.click(*NOTICE)
    wait_until(lambda: f"update {UPDATE_VERSION}: downloading" in data.log(), "the download started")
    settled_header(idle, "update_downloading")
    (app.home / DOWNLOAD_FLAG).touch()
    wait_until(lambda: f"update {UPDATE_VERSION}: ready" in data.log(), "the download ready")
    assert (app.home / "updates" / UPDATE_VERSION / "app" / "bounty-board.exe").exists()
    settled_header(idle, "update_ready")


def test_restart_to_update_starts_the_helper_and_quits_cleanly(idle, app, data):
    idle.click(*NOTICE)
    assert app.wait_for_exit() == 0
    helper = json.loads((app.home / HELPER_FILE).read_text(encoding="utf-8"))
    assert helper["prepared"] == str(app.home / "updates" / UPDATE_VERSION / "app")
    assert helper["target"] == str(app.home / "installed_app")
    log = data.log()
    for step in ("restarting to update to", "quit requested", "scheduler stopped", "harness stopped"):
        assert step in log, f"missing from the log: {step}"
    assert data.errors() == ""


def test_the_next_start_offers_restart_without_downloading_again(app, data):
    window = app.launch()
    rest(window)
    settled_header(window, "update_ready")
    assert f"version {UPDATE_VERSION} was prepared by an earlier run" in data.log()
