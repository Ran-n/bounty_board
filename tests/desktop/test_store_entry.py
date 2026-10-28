#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/28 09:29:18.938350
Revised: 2026/10/28 09:29:37.346857

Entering a store event that asks a questionnaire, in the real window: the
chip row turns into the questions in place, Register stays dimmed until the
required ones are answered, Back brings the chips back, and Register sends
the answers (the fake TCG+ logs how many) and shows the player in.
"""

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import Questionnaire, changed, go, rest
from tests.desktop.conftest import Harness
from tests.desktop.world import QUESTIONNAIRE_ENV

pytestmark = pytest.mark.desktop


@pytest.fixture(scope="module")
def app(home):
    harness = Harness(home, {QUESTIONNAIRE_ENV: "1"})
    harness.launch()
    try:
        harness.restart()  # the first start adds the player only after the TCG+ sessions were read
        yield harness
    finally:
        harness.stop()


@pytest.fixture
def tab(idle):
    go(idle, "stores")
    return idle


def _open(window, data) -> None:
    asked = data.log().count("question(s) to answer")
    window.click(*Questionnaire.CHIP)
    rest(window)
    wait_until(lambda: data.log().count("question(s) to answer") > asked, "TCG+ to hand the questions back")


def test_back_brings_the_chips_back(tab, data):
    chips = tab.shot(settle=0)
    _open(tab, data)
    form = tab.shot(settle=0.8)
    assert changed(tab, chips, form, Questionnaire.FORM) > 3, "the questionnaire did not open in place"

    tab.click(*Questionnaire.BACK)
    rest(tab)
    assert changed(tab, chips, tab.shot(settle=0.8), Questionnaire.FORM) < 1, "Back did not bring the chips back"


def test_answering_the_required_questions_lights_register_and_enters(tab, data):
    _open(tab, data)
    dimmed = tab.shot(settle=0.8)
    tab.click(*Questionnaire.PLAYED_NO)
    rest(tab)
    assert changed(tab, dimmed, tab.shot(settle=0.5), Questionnaire.REGISTER) < 1, "Register lit with one answer"

    tab.click(*Questionnaire.NOTICED_FRIEND)
    rest(tab)
    lit = tab.shot(settle=0.5)
    assert changed(tab, dimmed, lit, Questionnaire.REGISTER) > 20, "Register stayed dimmed"

    left, top, right, bottom = Questionnaire.REGISTER
    tab.click((left + right) // 2, (top + bottom) // 2)
    wait_until(lambda: "2 answer(s): registered" in data.log(), "the entry sent with both answers")
    assert changed(tab, lit, tab.shot(settle=0.8), Questionnaire.FORM) > 3, "the chips did not come back"
    assert not data.errors()
