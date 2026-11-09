#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:44.412432
Revised: 2026/11/08 14:39:28.242995

The Stores tab: a store's name opens its page (remembered), where it can be
made a favourite (saved in the settings, starred) and its Map button opens
the app's Map tab; "Favourites only" and "Show past" are saved; the radius
slider narrows the list at once, and widening it searches TCG+ again; every
card shows how many players are in without opening Details, a full event's
badge in the full colour.
"""

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import Map, Stores, changed, go, rest, selected_tab

pytestmark = pytest.mark.desktop

DRAGON_CARDS = 7


@pytest.fixture
def tab(idle, data):
    """The Stores tab, once both cards' players-in counts are read: each read redraws its card, and a click
    landing on the card while it is redrawn is lost."""
    go(idle, "stores")
    wait_until(
        lambda: "read TCG+ event 101: 12 entered" in data.log() and "read TCG+ event 102: 32 entered" in data.log(),
        "both cards' TCG+ pages read when shown",
    )
    idle.shot(settle=0.5)
    return idle


def _filters(data) -> dict:
    return data.view()["stores"]


def test_a_store_name_opens_its_page_and_back_returns_to_the_list(tab, data):
    listed = tab.shot(settle=0)
    tab.click(*Stores.FIRST_STORE)
    wait_until(lambda: _filters(data)["open_store"] == DRAGON_CARDS, "Dragon Cards saved as the open store")
    assert changed(tab, listed, tab.shot(settle=0.5), Stores.LIST) > 5, "the store page did not open"

    tab.click(*Stores.PAGE_BACK)
    wait_until(lambda: _filters(data)["open_store"] is None, "back to the list, saved")
    assert changed(tab, listed, tab.shot(settle=0.5), Stores.LIST) < 1.0, "the list did not come back"


def test_a_store_is_made_a_favourite_from_its_page(tab, data):
    tab.click(*Stores.FIRST_STORE)
    tab.shot(settle=0.5)
    tab.click(*Stores.PAGE_FAVOURITE)
    wait_until(lambda: DRAGON_CARDS in data.settings()["stores"]["favourite_stores"], "Dragon Cards saved as favourite")
    tab.click(*Stores.PAGE_FAVOURITE)
    wait_until(lambda: not data.settings()["stores"]["favourite_stores"], "Dragon Cards no longer a favourite")
    tab.click(*Stores.PAGE_BACK)


def test_favourites_only_and_show_past_are_saved(tab, data):
    for point, key in ((Stores.FAVOURITES_ONLY, "favourites_only"), (Stores.SHOW_PAST, "show_past")):
        tab.click(*point)
        wait_until(lambda key=key: _filters(data)[key], f"{key} saved as on")
        tab.click(*point)
        wait_until(lambda key=key: not _filters(data)[key], f"{key} saved as off")


def test_the_map_button_opens_the_map_tab_on_the_store(tab, data):
    go(tab, "map")
    plain_map = tab.shot(settle=1.0)
    go(tab, "stores")

    tab.click(*Stores.FIRST_MAP)
    rest(tab)
    shot = tab.shot(settle=1.5)

    assert selected_tab(tab, shot) == "map"
    wait_until(lambda: data.view()["tab"] == "map", "the Map tab saved as open")
    assert changed(tab, plain_map, shot, Map.PANEL) > 10, "no store panel beside the map"


def test_the_radius_slider_narrows_at_once_and_widening_searches_again(tab, data):
    listed = tab.shot(settle=0)
    tab.click(*Stores.RADIUS_10)
    rest(tab)
    wait_until(lambda: _filters(data)["radius_km"] == 10, "10 km saved as the Stores tab's radius")
    narrowed = tab.shot(settle=0.5)
    assert changed(tab, listed, narrowed, Stores.LIST) > 2, "Pontevedra Games (22 km) still listed"

    tab.click(*Stores.RADIUS_150)
    rest(tab)
    wait_until(lambda: _filters(data)["radius_km"] == 150, "150 km saved as the Stores tab's radius")
    widened = tab.shot(settle=2.0)  # the search on its own, then the refresh
    assert changed(tab, listed, widened, Stores.BELOW_SECOND_CARD) > 2, (
        "Coruña Duel Hall (127 km) not found by a search"
    )

    tab.click(*Stores.RADIUS_RESET)
    rest(tab)
    wait_until(lambda: _filters(data)["radius_km"] is None, "the radius back to the one in settings")
    back = tab.shot(settle=0.5)
    for box in (Stores.LIST, Stores.BELOW_SECOND_CARD):
        assert changed(tab, listed, back, box) < 1.0, "the list did not come back"


def _apart(a: tuple[int, int, int], b: tuple[int, int, int]) -> int:
    return sum(abs(x - y) for x, y in zip(a, b, strict=True))


def test_every_card_shows_its_players_in_without_details(tab, data):
    wait_until(
        lambda: "read TCG+ event 101: 12 entered" in data.log() and "read TCG+ event 102: 32 entered" in data.log(),
        "both cards' TCG+ pages read when shown",
    )
    assert _filters(data)["open_details"] == []
    shot = tab.shot(settle=1.0)

    def pixel(point: tuple[int, int]) -> tuple[int, int, int]:
        return shot.pixel(*tab.point(*point))

    assert _apart(pixel(Stores.FIRST_PLAYERS_BADGE), pixel(Stores.FIRST_FEE_BADGE)) < 6, "open places not neutral"
    assert _apart(pixel(Stores.SECOND_PLAYERS_BADGE), pixel(Stores.SECOND_FEE_BADGE)) > 15, "full not marked"


def test_details_unfold_in_two_steps_and_are_saved(tab, data):
    closed = tab.shot(settle=0.5)
    tab.click(*Stores.FIRST_DETAILS)
    wait_until(lambda: _filters(data)["open_details"] == [101], "Dragon Cards' event details saved as open")
    first = tab.shot(settle=1.5)
    assert changed(tab, closed, first, Stores.FIRST_CARD) > 3, "no details unfolded"
    try:
        tab.click(*Stores.FIRST_MORE_DETAILS)
        wait_until(lambda: _filters(data)["more_details"] == [101], "more details saved as open")
        assert changed(tab, first, tab.shot(settle=1.5), Stores.FIRST_CARD) > 3, "no more details unfolded"
    finally:
        tab.click(*Stores.FIRST_DETAILS)
        wait_until(
            lambda: _filters(data)["open_details"] == _filters(data)["more_details"] == [],
            "the details saved as closed",
        )
    rest(tab)  # no hover tooltip in the way
    assert changed(tab, closed, tab.shot(settle=1.5), Stores.FIRST_CARD) < 1.0, "the details stayed open"
    assert "ERROR" not in data.errors()
