#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 19:25:00.089145
Revised: 2026/11/21 19:25:00.089145

A weekly habit set up from a store event, in the real window: in the
``world.AUTO_ENTRY_ENV`` world (Dragon Cards' Saturday event opens for
registration 150 s into the run), "Enter … here every Saturday" in its
Details adds a rule, the rule arms the event by itself (its chip fills with
the accent colour), and the rule is on the player's card after a restart.
"""

import os

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import AutoEntry, go, is_accent, rest
from tests.desktop.conftest import Harness
from tests.desktop.world import AUTO_ENTRY_ENV

pytestmark = pytest.mark.desktop

SHOTS_ENV = "BOUNTY_BOARD_TEST_SHOTS"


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
        shot.save(os.path.join(folder, f"auto_entry_rules_{name}.png"))


def _filled(window, shot) -> int:
    return shot.count(window.box(*AutoEntry.CHIP_BOX), is_accent)


def test_the_weekly_shortcut_adds_a_rule_that_arms_the_event(app, idle, data):
    go(idle, "stores")
    before = idle.shot(settle=0.8)
    idle.click(*AutoEntry.DETAILS)
    rest(idle)
    _save(idle.shot(settle=1.0), "details")
    idle.click(*AutoEntry.EVERY_SATURDAY)
    wait_until(lambda: "armed for TCG+ event 101 by a rule" in data.log(), "the rule to arm the event", 40)
    rest(idle)
    armed = idle.shot(settle=0.8)
    _save(armed, "armed")
    assert _filled(idle, armed) > 3 * max(_filled(idle, before), 50), "the rule's arm doesn't show on the chip"

    window = app.restart()
    go(window, "players")
    cards = window.shot(settle=1.0)
    _save(cards, "players")
    saturday = cards.count(window.box(*AutoEntry.RULE_SATURDAY), is_accent)
    monday = cards.count(window.box(*AutoEntry.RULE_MONDAY), is_accent)
    assert saturday > monday + 10, "the rule's Saturday isn't ticked, or its Monday is"
    assert not data.errors()
