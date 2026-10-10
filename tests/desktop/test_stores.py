#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:44.412432
Revised: 2026/10/10 14:08:44.412432

The Stores tab: a store's name opens its page (remembered), where it can be
made a favourite (saved in the settings, starred) and its Map button opens
the app's Map tab; "Favourites only" and "Show past" are saved.
"""

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import Map, Stores, changed, go, rest, selected_tab

pytestmark = pytest.mark.desktop

DRAGON_CARDS = 7


@pytest.fixture
def tab(idle):
    go(idle, "stores")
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
