#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:13.704756
Revised: 2026/10/10 15:35:13.704756

The shared player filter dropdown: options per player, greyed out without
players, what each pick keeps, and the fall back when a picked player is gone.
"""

import flet as ft
import pytest

from bounty_board.domain.players import Player
from bounty_board.domain.preferences import GOING_ANYONE
from bounty_board.ui.views.player_filter import PlayerFilter

pytestmark = pytest.mark.ui

RAN, ANA = Player(id=1, username="ran"), Player(id=2, first_name="Ana")


def _filter(value: str = "") -> tuple[PlayerFilter, ft.Dropdown]:
    dropdown = ft.Dropdown(value=value)
    return PlayerFilter(dropdown, "All", "Anyone", "Tip", "Sign someone in"), dropdown


@pytest.mark.parametrize(
    ("players", "keys"),
    [
        ([], ["", GOING_ANYONE]),
        ([RAN], ["", GOING_ANYONE, "1"]),
        ([RAN, ANA], ["", GOING_ANYONE, "1", "2"]),
    ],
)
def test_one_option_per_player_after_all_and_anyone(players, keys):
    f, dropdown = _filter()
    f.set_players(players)
    assert [o.key for o in dropdown.options] == keys
    assert [o.text for o in dropdown.options][:2] == ["All", "Anyone"]


def test_players_are_listed_by_handle():
    f, dropdown = _filter()
    f.set_players([RAN, ANA])
    assert [o.text for o in dropdown.options][2:] == ["ran", "Ana"]


def test_greyed_out_and_says_why_without_players():
    f, dropdown = _filter()
    f.set_players([])
    assert dropdown.disabled and dropdown.tooltip == "Sign someone in"
    f.set_players([RAN])
    assert not dropdown.disabled and dropdown.tooltip == "Tip"


@pytest.mark.parametrize(("value", "picked"), [("", None), (GOING_ANYONE, frozenset({1, 2})), ("2", frozenset({2}))])
def test_picked(value, picked):
    f, _ = _filter(value)
    f.set_players([RAN, ANA])
    assert f.picked() == picked


def test_a_missing_players_pick_falls_back_to_everything():
    f, dropdown = _filter("9")
    assert f.set_players([RAN]) is True
    assert dropdown.value == "" and f.value == "" and f.picked() is None
    assert f.set_players([RAN]) is False  # nothing left to fall back from


def test_a_pick_of_a_listed_player_stays():
    f, _ = _filter("1")
    assert f.set_players([RAN]) is False and f.value == "1"
