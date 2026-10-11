#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:44.050231
Revised: 2026/10/11 15:48:21.763937

The Players tab: adding a player, typing their details (saved as typed) and deleting them from the ⋮ menu.
"""

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import Players, changed, go
from tests.desktop.window import ENTER

pytestmark = pytest.mark.desktop


@pytest.fixture
def tab(idle):
    go(idle, "players")
    return idle


def _players(data) -> int:
    return data.value("SELECT count(*) FROM player")


def test_add_player_adds_an_empty_card_and_row(tab, data):
    before = tab.shot(settle=0)
    tab.click(*Players.ADD)
    wait_until(lambda: _players(data) == 2, "a second player saved")
    assert changed(tab, before, tab.shot(settle=0.5), Players.SECOND_CARD) > 5, "no second card"


def test_a_typed_first_name_is_saved(tab, data):
    tab.click(*Players.FIRST_NAME)
    tab.type("Ana")
    tab.press(ENTER)
    wait_until(lambda: data.rows("SELECT 1 FROM player WHERE first_name = 'Ana'"), "the first name saved")


def _ask_to_delete_the_second(tab) -> None:
    """Delete sits in the card's ⋮ menu."""
    tab.click(*Players.SECOND_MORE)
    tab.shot(settle=0.5)
    tab.click(*Players.DELETE_ITEM)


def test_delete_asks_first_and_keep_keeps_the_player(tab, data):
    _ask_to_delete_the_second(tab)
    tab.shot(settle=0.5)
    tab.click(*Players.KEEP)
    tab.shot(settle=0.5)
    assert _players(data) == 2


def test_delete_removes_the_player_once_confirmed(tab, data):
    before = tab.shot(settle=0)
    _ask_to_delete_the_second(tab)
    tab.shot(settle=0.5)
    assert _players(data) == 2, "deleted without asking"
    tab.click(*Players.CONFIRM_DELETE)
    wait_until(lambda: _players(data) == 1, "the second player deleted")
    assert changed(tab, before, tab.shot(settle=0.5), Players.SECOND_CARD) > 5, "the second card is still drawn"
