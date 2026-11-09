#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:43.839588
Revised: 2026/11/08 14:39:28.137009

The All events tab: the search narrows the cards and is saved, and so are "Show removed", the order and the
level chips.
"""

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import Events, changed, go
from tests.desktop.window import ENTER

pytestmark = pytest.mark.desktop


@pytest.fixture
def tab(idle):
    go(idle, "events")
    return idle


def _filters(data) -> dict:
    return data.view()["events"]


def test_the_search_narrows_the_cards_and_is_saved(tab, data):
    before = tab.shot(settle=0)
    tab.click(*Events.SEARCH)
    tab.type("fest")
    tab.press(ENTER)
    wait_until(lambda: _filters(data)["query"] == "fest", "the search saved")
    assert changed(tab, before, tab.shot(settle=0.3), Events.LIST) > 2, "the cards did not change"

    tab.click(*Events.SEARCH)  # Enter submitted the search and took the focus away
    tab.clear_field()
    tab.press(ENTER)
    wait_until(lambda: _filters(data)["query"] == "", "the cleared search saved")
    assert changed(tab, before, tab.shot(settle=0.3), Events.LIST) < 1.0, "the cards did not come back"


def test_show_removed_is_saved(tab, data):
    tab.click(*Events.SHOW_REMOVED)
    wait_until(lambda: _filters(data)["show_removed"], "show_removed saved as on")
    tab.click(*Events.SHOW_REMOVED)
    wait_until(lambda: not _filters(data)["show_removed"], "show_removed saved as off")


def test_the_order_button_switches_and_is_saved(tab, data):
    before = tab.shot(settle=0)
    tab.click(*Events.ORDER)
    wait_until(lambda: _filters(data)["order"] == "published", "the order saved as recently published")
    assert changed(tab, before, tab.shot(settle=0.3), Events.GROUP_TITLE) > 3, "the group title did not change"
    tab.click(*Events.ORDER)
    wait_until(lambda: _filters(data)["order"] == "soon", "the order saved as soon to happen")


def test_a_level_chip_narrows_the_cards_and_is_saved(tab, data):
    before = tab.shot(settle=0)
    tab.click(*Events.REGIONAL)
    wait_until(lambda: _filters(data)["levels"] == ["major"], "Regional unpicked")
    assert changed(tab, before, tab.shot(settle=0.3), Events.LIST) > 2, "the cards did not change"
    tab.click(*Events.REGIONAL)
    wait_until(lambda: _filters(data)["levels"] is None, "every level picked again")
