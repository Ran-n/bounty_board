#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/23 08:02:40.187143
Revised: 2026/11/23 08:02:40.187143

A new version published without its signature, in the real window: the app says in Settings that it has no
build yet and the header shows no notice, before or after a restart.
"""

import os

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import go, is_accent, rest
from tests.desktop.conftest import Harness
from tests.desktop.test_updates import NOTICE_BOX
from tests.desktop.world import UNSIGNED_ENV, UPDATE_ENV, UPDATE_VERSION

pytestmark = pytest.mark.desktop

SHOTS_ENV = "BOUNTY_BOARD_TEST_SHOTS"


@pytest.fixture(scope="module")
def app(home):
    harness = Harness(home, {UPDATE_ENV: "1", UNSIGNED_ENV: "1"})
    harness.launch()
    try:
        yield harness
    finally:
        harness.stop()


def _accent_in_notice(window) -> int:
    return window.shot(settle=0.3).count(window.box(*NOTICE_BOX), is_accent)


def test_an_unsigned_version_is_never_offered(idle, app, data):
    wait_until(lambda: f"release {UPDATE_VERSION} has no signed build yet" in data.log(), "the check to run", 30)
    rest(idle)
    assert _accent_in_notice(idle) < 10, "the header offers an unsigned version"
    go(idle, "settings")
    app.scroll("end")
    shot = idle.shot(settle=1.0)
    folder = os.environ.get(SHOTS_ENV)
    if folder:
        shot.save(os.path.join(folder, "update_unsigned_settings.png"))
    window = app.restart()
    rest(window)
    assert _accent_in_notice(window) < 10, "the header offers an unsigned version after a restart"
    assert not data.errors()
