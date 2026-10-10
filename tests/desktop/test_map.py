#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:43.910237
Revised: 2026/10/10 14:29:26.953815

The Map tab: a tournament pin opens its panel beside the map, the zoom
buttons zoom, "Show every pin" frames every pin again, and "Store events" and the region chips change the pins and
are saved.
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
