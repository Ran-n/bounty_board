#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:44.490870
Revised: 2026/10/10 14:08:44.490870

The Tournaments tab: the search, region chips and "Show past" filter the
list and are saved; a card's Prizes and "Who's going" panels open in place
(marking a player as going is saved); its Map button opens the app's own Map
tab on that venue.
"""

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import Map, Tournaments, changed, go, is_prize_picture, rest, selected_tab
from tests.desktop.window import ENTER

pytestmark = pytest.mark.desktop


@pytest.fixture
def tab(idle):
    go(idle, "regionals")
    return idle


def _filters(data) -> dict:
    return data.view()["regionals"]


def test_the_search_narrows_the_list_and_is_saved(tab, data):
    before = tab.shot(settle=0)
    tab.click(*Tournaments.SEARCH)
    tab.type("porto")
    tab.press(ENTER)
    wait_until(lambda: _filters(data)["query"] == "porto", "the search saved")
    assert changed(tab, before, tab.shot(settle=0.3), Tournaments.COUNT) > 1.0, "the count did not change"

    tab.click(*Tournaments.SEARCH)  # Enter submitted the search and took the focus away
    tab.clear_field()
    tab.press(ENTER)
    wait_until(lambda: _filters(data)["query"] == "", "the cleared search saved")
    assert changed(tab, before, tab.shot(settle=0.3), Tournaments.COUNT) < 1.0, "the full list did not come back"


def test_a_region_chip_hides_its_tournaments_and_is_saved(tab, data):
    before = tab.shot(settle=0)
    tab.click(*Tournaments.REGION_OCEANIA)
    wait_until(lambda: "Oceania" not in (_filters(data)["regions"] or ["Oceania"]), "Oceania left out and saved")
    assert changed(tab, before, tab.shot(settle=0.3), Tournaments.COUNT) > 1.0, "Sydney is still counted"

    tab.click(*Tournaments.REGION_OCEANIA)
    wait_until(lambda: "Oceania" in (_filters(data)["regions"] or ["Oceania"]), "Oceania back and saved")


def test_show_past_is_saved(tab, data):
    tab.click(*Tournaments.SHOW_PAST)
    wait_until(lambda: _filters(data)["show_past"], "show_past saved as on")
    tab.click(*Tournaments.SHOW_PAST)
    wait_until(lambda: not _filters(data)["show_past"], "show_past saved as off")


def test_the_map_button_opens_the_map_tab_on_the_venue(tab, data):
    go(tab, "map")
    plain_map = tab.shot(settle=1.0)
    go(tab, "regionals")

    tab.click(*Tournaments.MAP)
    rest(tab)
    shot = tab.shot(settle=1.5)

    assert selected_tab(tab, shot) == "map"
    wait_until(lambda: data.view()["tab"] == "map", "the Map tab saved as open")
    assert changed(tab, plain_map, shot, Map.PANEL) > 10, "no venue panel beside the map"
    tab.click(*Map.PANEL_CLOSE)
    go(tab, "regionals")


def test_prizes_open_with_their_pictures_and_close_again(tab):
    tab.click(*Tournaments.PRIZES)
    rest(tab)
    opened = tab.shot(settle=0.8)
    assert opened.count(tab.box(*Tournaments.BELOW_FIRST_CARD), is_prize_picture) > 500, "no prize picture shown"
    tab.click(*Tournaments.PRIZES)
    rest(tab)
    closed = tab.shot(settle=0.8)
    assert closed.count(tab.box(*Tournaments.BELOW_FIRST_CARD), is_prize_picture) == 0, "the prizes stayed open"


def test_marking_a_player_as_going_is_saved(tab, data):
    tab.click(*Tournaments.WHOS_GOING)
    tab.shot(settle=0.6)
    tab.click(*Tournaments.GOING)
    wait_until(
        lambda: data.rows(
            "SELECT 1 FROM attendance JOIN regional ON regional.id = attendance.regional_id "
            "WHERE regional.organizer = 'Sydney Cup'"
        ),
        "the player saved as going to Sydney",
    )
    tab.click(*Tournaments.GOING_ONCE_MARKED)
    wait_until(lambda: not data.rows("SELECT 1 FROM attendance"), "the player no longer going")
