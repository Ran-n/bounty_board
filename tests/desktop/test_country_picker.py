#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:03:55.648928
Revised: 2026/10/10 14:08:43.751371

The Players tab's country pickers in the real window: hovering shows the
tooltip only, a click opens the menu, Esc or a click outside shuts it, and
picking a country from a search saves it.

Positions are window coordinates at 100% scale for the harness's fixed
window size; each test first checks the picker's flag is where it expects,
so a layout change fails with a clear message instead of a false result.
"""

import sqlite3
from dataclasses import dataclass

import pytest

from tests.desktop.board import RAIL_BLANK, go, rest

pytestmark = pytest.mark.desktop


@pytest.fixture
def idle(idle):
    """The idle window, on the Players tab."""
    go(idle, "players")
    rest(idle)
    idle.shot(settle=0.3)
    return idle


OPEN = 4.0
"""Mean colour difference over the menu's area above which the menu counts as open (an open one is ~20+)."""


@dataclass(frozen=True)
class Picker:
    name: str
    button: tuple[int, int]
    flag: tuple[int, int]
    menu: tuple[int, int, int, int]
    """Inside the open menu, clear of the button's tooltip."""
    first_row: tuple[int, int]
    column: str
    saved: str


COUNTRY = Picker("country", (175, 304), (166, 304), (200, 420, 420, 700), (228, 409), "country", "Portugal")
PHONE = Picker("phone", (757, 256), (750, 256), (780, 380, 1000, 640), (812, 361), "phone_country", "PT")
PICKERS = pytest.mark.parametrize("picker", [COUNTRY, PHONE], ids=lambda p: p.name)


def _assert_spanish_flag(window, picker: Picker) -> None:
    shot, (x, y) = window.shot(settle=0), picker.flag
    left, top, right, bottom = window.box(x - 8, y - 7, x + 8, y + 7)
    colours = [shot.pixel(px, py) for px in range(left, right) for py in range(top, bottom)]
    yellow = any(r > 200 and g > 150 and b < 80 for r, g, b in colours)
    red = any(r > 150 and g < 60 and b < 60 for r, g, b in colours)
    assert yellow and red, f"no Spanish flag around {picker.flag}: has the layout moved?"


def _menu_change(window, before, picker: Picker) -> float:
    return window.shot().difference(before, window.box(*picker.menu))


@PICKERS
def test_hovering_a_picker_does_not_open_its_menu(idle, picker):
    _assert_spanish_flag(idle, picker)
    before = idle.shot(settle=0)
    idle.move(*picker.button)
    assert _menu_change(idle, before, picker) < OPEN


@PICKERS
def test_clicking_a_picker_opens_its_menu_and_escape_shuts_it(idle, picker):
    _assert_spanish_flag(idle, picker)
    before = idle.shot(settle=0)
    idle.click(*picker.button)
    assert _menu_change(idle, before, picker) > OPEN
    idle.escape()
    assert _menu_change(idle, before, picker) < OPEN


@PICKERS
def test_clicking_outside_shuts_an_open_menu(idle, picker):
    before = idle.shot(settle=0)
    idle.click(*picker.button)
    assert _menu_change(idle, before, picker) > OPEN
    idle.click(*RAIL_BLANK)
    assert _menu_change(idle, before, picker) < OPEN


def test_hovering_the_other_picker_while_a_menu_is_open_leaves_it_shut(idle):
    before = idle.shot(settle=0)
    idle.click(*PHONE.button)
    assert _menu_change(idle, before, PHONE) > OPEN
    idle.move(*COUNTRY.button)
    assert _menu_change(idle, before, COUNTRY) < OPEN


@PICKERS
def test_picking_a_searched_country_saves_it_and_shuts_the_menu(idle, home, picker):
    _assert_spanish_flag(idle, picker)
    before = idle.shot(settle=0)
    idle.click(*picker.button)
    idle.shot()
    idle.type("portugal")
    idle.click(*picker.first_row)
    assert _menu_change(idle, before, picker) < OPEN
    with sqlite3.connect(home / "bounty_board.db") as db:
        (saved,) = db.execute(f"SELECT {picker.column} FROM player").fetchone()  # noqa: S608 - column from the test table
    assert saved == picker.saved
