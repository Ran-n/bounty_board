#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/28 09:29:56.585670
Revised: 2026/10/28 09:29:56.585670

A TCG+ refusal in the real window, in German (the longest texts): entering
Dragon Cards while already entered at Hobby Port an hour later shows the
two-hour clash naming Hobby Port, in full in the message bar, and Dragon
Cards' chip stays not entered.
"""

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import changed, go, rest
from tests.desktop.conftest import Harness
from tests.desktop.world import CLASH_ENV, LANGUAGE_ENV

pytestmark = pytest.mark.desktop

CHIP = (429, 364)
"""Dragon Cards' "Bei TCG+ anmelden" chip for the signed-in player, in German."""
CHIP_BOX = (343, 348, 515, 380)
MESSAGE_BAR = (8, 745, 1172, 812)
CLASH = (
    "Spieler ohne Namen ist bereits bei Hobby Port, Sa. 10. Okt. · 18:00 angemeldet, das weniger als 2 Stunden vor "
    "oder nach Dragon Cards, Sa. 10. Okt. · 17:00, beginnt. TCG+ erlaubt nur eine Anmeldung pro Zeitraum: Melde "
    "Spieler ohne Namen zuerst dort ab."
)


@pytest.fixture(scope="module")
def app(home):
    harness = Harness(home, {CLASH_ENV: "1", LANGUAGE_ENV: "de"})
    harness.launch()
    try:
        harness.restart()  # the first start adds the player only after the TCG+ sessions were read
        yield harness
    finally:
        harness.stop()


def test_a_clash_names_the_other_entry_in_full(idle, data):
    go(idle, "stores")
    rest(idle)
    before = idle.shot(settle=0.5)
    idle.click(*CHIP)
    wait_until(lambda: "clashes with their entry in event 104" in data.log(), "the clash to be placed")
    after = idle.shot(settle=0.6)
    assert f"shown to user: {CLASH}" in data.log()
    assert changed(idle, before, after, MESSAGE_BAR) > 20, "no message bar"
    assert changed(idle, before, after, CHIP_BOX) < 1, "Dragon Cards' chip changed: it is not entered"
