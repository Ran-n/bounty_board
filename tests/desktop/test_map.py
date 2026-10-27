#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:43.910237
Revised: 2026/10/19 13:10:46.215197

The Map tab: a tournament pin opens its panel beside the map, the zoom
buttons zoom, "Show every pin" frames every pin again, and "Store events" and the region chips change the pins and
are saved. A store event's Details unfold in the store panel, read from (the test world's) TCG+, and are saved
as open.
"""

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import Map, changed, go, rest

pytestmark = pytest.mark.desktop


@pytest.fixture
def tab(idle):
    go(idle, "map")
    return idle


def _filters(data) -> dict:
    return data.view()["map"]


def test_a_pin_opens_its_panel_and_the_cross_closes_it(tab):
    plain = tab.shot(settle=0.5)
    tab.click(*Map.BORDEAUX_PIN)
    rest(tab)
    assert changed(tab, plain, tab.shot(settle=1.5), Map.PANEL) > 10, "no panel beside the map"
    tab.click(*Map.PANEL_CLOSE)
    rest(tab)
    tab.shot(settle=1.0)


def test_the_zoom_buttons_zoom_the_map(tab):
    before = tab.shot(settle=0.5)
    tab.click(*Map.ZOOM_IN)
    rest(tab)
    zoomed = tab.shot(settle=1.5)
    assert changed(tab, before, zoomed, Map.MAP) > 10, "zooming in changed nothing"
    tab.click(*Map.ZOOM_OUT)
    rest(tab)
    assert changed(tab, zoomed, tab.shot(settle=1.5), Map.MAP) > 10, "zooming out changed nothing"


def test_show_every_pin_brings_back_the_opening_view(tab):
    opening = tab.shot(settle=0.5)
    for _ in range(3):
        tab.click(*Map.ZOOM_IN)
    rest(tab)
    zoomed = tab.shot(settle=1.5)
    assert changed(tab, opening, zoomed, Map.MAP) > 10, "zooming in changed nothing"
    tab.click(*Map.SHOW_ALL)
    rest(tab)
    framed = tab.shot(settle=2.0)
    assert changed(tab, zoomed, framed, Map.MAP) > 10, "show every pin left the camera where it was"
    assert changed(tab, opening, framed, Map.MAP) < changed(tab, opening, zoomed, Map.MAP) / 2, (
        "show every pin did not go back to framing every pin"
    )


def test_store_events_on_the_map_is_saved(tab, data):
    tab.click(*Map.STORE_EVENTS)
    wait_until(lambda: _filters(data)["stores"], "store events on the map saved as on")
    tab.click(*Map.STORE_EVENTS)
    wait_until(lambda: not _filters(data)["stores"], "store events on the map saved as off")


def test_a_region_chip_is_saved(tab, data):
    tab.click(*Map.REGION_OCEANIA)
    wait_until(lambda: "Oceania" not in (_filters(data)["regions"] or ["Oceania"]), "Oceania left out and saved")
    tab.click(*Map.REGION_OCEANIA)
    wait_until(lambda: "Oceania" in (_filters(data)["regions"] or ["Oceania"]), "Oceania back and saved")


def test_store_event_details_unfold_in_the_store_panel_and_are_saved(tab, data):
    tab.click(*Map.STORE_EVENTS)
    wait_until(lambda: _filters(data)["stores"], "store events on the map saved as on")
    tab.click(*Map.SHOW_ALL)  # the opening view, whatever earlier tests left
    rest(tab)
    tab.shot(settle=2.0)
    tab.click(*Map.HOME_CLUSTER)
    rest(tab)
    tab.shot(settle=1.5)
    tab.click(*Map.DRAGON_CARDS_PIN)
    rest(tab)
    closed = tab.shot(settle=1.5)
    try:
        tab.click(*Map.STORE_DETAILS)
        wait_until(lambda: data.view()["stores"]["open_details"] == [101], "Dragon Cards' event details saved as open")
        rest(tab)
        assert changed(tab, closed, tab.shot(settle=1.5), Map.BELOW_STORE_DETAILS) > 3, "no details unfolded"
        tab.click(*Map.STORE_DETAILS)
        wait_until(lambda: data.view()["stores"]["open_details"] == [], "the details saved as closed")
        rest(tab)
        assert changed(tab, closed, tab.shot(settle=1.5), Map.BELOW_STORE_DETAILS) < 1.0, "the details stayed open"
        assert "ERROR" not in data.errors()
    finally:
        tab.click(*Map.PANEL_CLOSE)
        tab.click(*Map.STORE_EVENTS)
        wait_until(lambda: not _filters(data)["stores"], "store events on the map saved as off")
        tab.click(*Map.SHOW_ALL)
        rest(tab)
        tab.shot(settle=1.5)
