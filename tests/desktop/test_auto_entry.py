#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:36:59.235602
Revised: 2026/11/21 19:17:19.865298

Arming a player for a store event in the real window, and the app entering
them by itself when registration opens: in the ``world.AUTO_ENTRY_ENV``
world, whose clock runs, Dragon Cards' event opens 150 s into the run. The
chip turns from an accent outline into an accent fill once armed, the arm
survives a restart, and at the opening the fake TCG+ gets the entry within
a second, the chip turns green and the AUTO-ENTRY alert is delivered.
"""

import json
import os
import re

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import AutoEntry, changed, go, is_accent, rest
from tests.desktop.conftest import Harness
from tests.desktop.world import AUTO_ENTRY_ENV, AUTO_ENTRY_OPENS_AFTER

pytestmark = pytest.mark.desktop

SHOTS_ENV = "BOUNTY_BOARD_TEST_SHOTS"
"""A folder: the test saves the window there at each state, to look at."""


@pytest.fixture(scope="module")
def app(home):
    harness = Harness(home, {AUTO_ENTRY_ENV: "1"})
    harness.launch()
    try:
        harness.restart()  # the first start adds the player only after the TCG+ sessions were read
        yield harness
    finally:
        harness.stop()


def _save(shot, name: str) -> None:
    folder = os.environ.get(SHOTS_ENV)
    if folder:
        shot.save(os.path.join(folder, f"auto_entry_{name}.png"))


def _filled(window, shot) -> int:
    """Pixels of the chip in the accent colour: an armed chip is filled with it, an unarmed one only outlined."""
    return shot.count(window.box(*AutoEntry.CHIP_BOX), is_accent)


def test_arm_then_entered_at_the_opening(app, idle, data):
    go(idle, "stores")
    unarmed = idle.shot(settle=0.8)
    _save(unarmed, "unarmed")
    idle.click(*AutoEntry.CHIP)
    wait_until(lambda: "armed for TCG+ event 101" in data.log(), "the arm saved")
    rest(idle)
    armed = idle.shot(settle=0.8)
    _save(armed, "armed")
    assert _filled(idle, armed) > 3 * max(_filled(idle, unarmed), 50), "the armed chip is not filled"

    window = app.restart()  # the arm is in the database: it comes back
    go(window, "stores")
    assert _filled(window, window.shot(settle=0.8)) > 3 * max(_filled(window, unarmed), 50), "the arm was lost"

    timeout = AUTO_ENTRY_OPENS_AFTER.total_seconds() + 30
    wait_until(lambda: "TCG+ event 101, try 1: registered" in data.log(), "the entry at the opening", timeout)
    sent = re.search(r"automatic entry: player 1, TCG\+ event 101, try 1: registered.*\((\d+) ms\)", data.log())
    assert sent is not None and int(sent.group(1)) < 1000
    wait_until(lambda: any("AUTO-ENTRY" in json.dumps(a) for a in data.sent()), "the AUTO-ENTRY alert", 10)
    rest(window)
    entered = window.shot(settle=0.8)
    _save(entered, "entered")
    assert changed(window, armed, entered, AutoEntry.CHIP_BOX) > 3, "the chip did not turn green"
    assert _filled(window, entered) < 50, "the chip still looks armed"
    assert not data.errors()
