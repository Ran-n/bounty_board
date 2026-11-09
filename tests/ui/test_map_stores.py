#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 12:38:11.424297
Revised: 2026/11/08 14:11:51.937469

Store events on the Map tab (chip, pins, panel, focus from the Stores tab),
camera moves without rebuilding the map, and reuse of built cards and pins.
"""

import datetime as dt
from dataclasses import replace
from unittest.mock import MagicMock

import flet as ft
import pytest

from bounty_board.application.board import StoreEventView
from bounty_board.ui.shell import MAP_TAB, Shell
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.map import FOCUS_ZOOM, MapView
from bounty_board.ui.views.map_stores import store_label, store_panel, store_places, store_summary
from bounty_board.ui.views.regionals import RegionalsView
from bounty_board.ui.views.store_bits import store_badges
from bounty_board.ui.views.store_details import EventDetails
from bounty_board.ui.views.store_entry import EntryActions
from bounty_board.ui.views.stores import StoresView
from tests.fakes import HOME, MADRID, NEAR, TOWN, store_event
from tests.ui.conftest import texts, walk, zoom_map

pytestmark = pytest.mark.ui


@pytest.fixture
def stocked(wired, settings):
    """Dragon Cards (two events, one cancelled) near home, Hobby Port in town, and a store without coordinates."""
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(
        store_event(1, store_id=7, where=NEAR),
        store_event(2, store_id=7, where=NEAR, starts_at=dt.datetime(2026, 10, 17, 17, tzinfo=MADRID)),
        store_event(3, store_id=7, where=NEAR, cancelled=True),
        store_event(4, store_id=30, store_name="Hobby Port", where=TOWN),
        store_event(5, store_id=50, store_name="Nowhere", where=None),
    )
    wired.stores.update()
    return wired


def store_markers(view):
    """Store pins, labelled or compact (the home pin has no tap and no store name)."""
    tips = [(m, getattr(getattr(m.content, "content", None), "tooltip", None) or "") for m in view._markers.markers]
    return [m for m, tip in tips if "Dragon Cards" in tip or "Hobby Port" in tip]


def tap(marker):
    marker.content.on_tap(None)


def test_card_cache_reuses_cards_with_the_same_key():
    cache, built = CardCache(), []

    def build(name):
        built.append(name)
        return ft.Text(name)

    a = cache.get("a", lambda: build("a"))
    cache.done()
    assert cache.get("a", lambda: build("a")) is a and built == ["a"]
    cache.done()
    cache.done()  # a render that didn't ask for "a" forgets it
    assert cache.get("a", lambda: build("a")) is not a and built == ["a", "a"]


def test_store_places_group_upcoming_located_events_by_store(services, stocked):
    places = store_places(services.board.store_events(), services.board.now(), None)
    assert [[v.event.id for v in p] for p in places] == [[1, 2], [4]]  # cancelled and unlocated left out
    focused = store_places(services.board.store_events(), services.board.now(), 7)
    assert [v.event.id for v in focused[0]] == [1, 3, 2]  # the focused store shows everything


def test_store_pins_follow_the_chip_and_it_is_remembered(fake_page, services, stocked):
    view = MapView(fake_page, services)
    view.refresh()
    assert store_markers(view) == [] and "store events" not in view._status.value
    view._stores_chip.selected = True
    view._stores_chip.on_select(None)
    zoom_map(view, 12)  # close enough for the two stores' pins to stand apart
    assert len(store_markers(view)) == 2 and "3 store events at 2 stores" in view._status.value
    assert services.settings.current.view.map.stores is True
    assert MapView(fake_page, services)._stores_chip.selected is True


def test_tapping_a_store_pin_opens_its_panel(fake_page, services, stocked):
    services.settings.update(lambda s: setattr(s.view.map, "stores", True))
    view = MapView(fake_page, services)
    view.refresh()
    tap(next(m for m in store_markers(view) if "Dragon Cards" in m.content.content.tooltip))
    shown = texts(view._panel)
    opens = [c for c in walk(view._panel) if isinstance(c, ft.FilledTonalButton) and c.content == "Open in TCG+"]
    registers = [c for c in walk(view._panel) if isinstance(c, ft.FilledButton) and c.content == "Register"]
    assert view._panel.visible and "Dragon Cards" in shown and len(opens) == 2 and len(registers) == 2
    assert "[October 2026] OP Store Tournament Event" in shown
    star = next(c for c in walk(view._panel) if isinstance(c, ft.OutlinedButton))
    assert star.content == "Add to favourite stores"
    star.on_click(None)
    assert services.settings.current.stores.favourite_stores == [7]
    assert any(isinstance(c, ft.FilledTonalButton) and c.content == "Favourite store" for c in walk(view._panel))
    next(c for c in walk(view._panel) if isinstance(c, ft.IconButton) and c.tooltip == "Close").on_click(None)
    assert not view._panel.visible


def test_store_pins_are_labelled_with_the_store_and_its_next_day(fake_page, services, stocked):
    services.settings.update(lambda s: setattr(s.view.map, "stores", True))
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 14, NEAR.latitude, NEAR.longitude)
    dragon = next(m for m in store_markers(view) if "Dragon Cards" in m.content.content.tooltip)
    assert texts(dragon.content) == ["Dragon Cards · 10 OCT +1"]  # its second event counted
    assert dragon.content.content.tooltip == "Dragon Cards · 10 OCT 17:00 · 2 events"
    assert any(isinstance(c, ft.Icon) and c.icon == ft.Icons.STOREFRONT for c in walk(dragon.content))


def test_a_long_store_name_is_cut_on_the_label_but_whole_in_the_tooltip(services, stocked):
    [dragon, _] = store_places(services.board.store_events(), services.board.now(), None)
    long = tuple(replace(v, event=replace(v.event, store_name="The Very Long Name Card Shop")) for v in dragon)
    assert store_label(long) == "The Very Long Name… · 10 OCT"
    assert store_summary(long).startswith("The Very Long Name Card Shop · ")
    assert store_label(dragon) == "Dragon Cards · 10 OCT"


def test_store_places_share_a_store_pin_zoomed_out(fake_page, services, stocked):
    services.settings.update(lambda s: setattr(s.view.map, "stores", True))
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 2)  # Dragon Cards and Hobby Port share a spot this far out
    [shared] = store_markers(view)
    assert any(isinstance(c, ft.Icon) and c.icon == ft.Icons.STOREFRONT for c in walk(shared.content))
    assert shared.content.content.tooltip.splitlines() == [
        "Dragon Cards · 10 OCT 17:00 · 2 events",
        "Hobby Port · 10 OCT 17:00",
    ]


def test_stores_map_button_focuses_the_store_in_the_app(fake_page, services, stocked):
    shell = Shell(fake_page, services)
    shell.start()
    stores = next(view for _, _, view in shell._tabs if isinstance(view, StoresView))
    stores.refresh()
    map_button = next(c for c in walk(stores.control) if isinstance(c, ft.TextButton) and c.content == "Map")
    map_button.on_click(None)
    assert shell._index == MAP_TAB and services.settings.current.view.tab == "map"
    assert shell._map._panel.visible and "Dragon Cards" in texts(shell._map._panel)
    assert len(store_markers(shell._map)) == 1  # only the focused store: the chip is off
    built = shell._map._holder.content
    assert built.initial_zoom == FOCUS_ZOOM
    assert (built.initial_center.latitude, built.initial_center.longitude) == (NEAR.latitude, NEAR.longitude)
    fake_page.launch_url.assert_not_called()


def test_store_without_coordinates_falls_back_to_google_maps(fake_page, services, stocked):
    shell = Shell(fake_page, services)
    shell.start()
    nowhere = next(v for v in services.board.store_events() if v.event.id == 5)
    shell.show_store_on_map(nowhere)
    assert shell._index != MAP_TAB
    fake_page.run_task.assert_called()  # the browser opens on the page loop
    fake_page.show_dialog.assert_called()


def test_focus_moves_the_existing_map_instead_of_rebuilding_it(fake_page, services, stocked):
    view = MapView(fake_page, services)
    view.refresh()
    built = view._holder.content
    fake_page.run_task.reset_mock()
    view.focus_store(30)
    view.refresh()
    assert view._holder.content is built
    fake_page.run_task.assert_called_once()
    assert view._panel.visible and "Hobby Port" in texts(view._panel)


def test_chips_change_pins_but_keep_the_map(fake_page, services, stocked):
    view = MapView(fake_page, services)
    view.refresh()
    built = view._holder.content
    view._stores_chip.selected = True
    view._stores_chip.on_select(None)
    assert view._holder.content is built and store_markers(view)


def test_unchanged_refresh_reuses_pins_and_cards(fake_page, services, stocked, seeded):
    services.settings.update(lambda s: setattr(s.view.map, "stores", True))
    view = MapView(fake_page, services)
    view.refresh()
    pins = list(view._markers.markers)
    view.refresh()
    assert all(a is b for a, b in zip(pins, view._markers.markers, strict=True))

    stores = StoresView(fake_page, services)
    stores.refresh()
    cards = list(stores._list.controls)
    stores.refresh()
    assert all(a is b for a, b in zip(cards, stores._list.controls, strict=True))
    stocked.store_source.returns(store_event(1, store_id=7, where=NEAR, capacity=8))
    stocked.stores.update()
    stores.refresh()
    assert stores._list.controls[1] is not cards[1]  # the changed event is rebuilt
    assert any("8 places" in t for t in texts(stores._list.controls[1]))

    tournaments = RegionalsView(fake_page, services)
    tournaments.refresh()
    cards = list(tournaments._list.controls)
    tournaments.refresh()
    assert all(a is b for a, b in zip(cards, tournaments._list.controls, strict=True))


def _panel(view, today=dt.date(2026, 10, 4)):
    entry, details = MagicMock(spec=EntryActions), MagicMock(spec=EventDetails)
    entry.row.return_value, details.button.return_value, details.panel.return_value = [], ft.Text("details"), []
    details.count.return_value = details.problem.return_value = None  # the page not read yet
    now = dt.datetime(2026, 10, 4, tzinfo=dt.UTC)
    return store_panel([view], now, today, entry, details, lambda url: None, lambda store_id: None, lambda: None)


def _view(**changes):
    event = changes.pop("event", replace(store_event(1), store_link=""))
    return StoreEventView(
        event, changes.pop("distance_km", None), False, dt.datetime(2026, 10, 1, tzinfo=dt.UTC), None, None
    )


def _link_buttons(body):
    return [c for c in walk(ft.Column(body)) if isinstance(c, ft.TextButton)]


def test_a_store_panel_without_distance_or_website_has_no_links_row():
    body = _panel(_view())
    assert not _link_buttons(body) and "Website" not in texts(ft.Column(body))


def test_a_store_panel_with_a_distance_but_no_website_shows_only_the_distance():
    body = _panel(_view(distance_km=12.0))
    assert "12 km" in texts(ft.Column(body)) and not _link_buttons(body)


def test_a_store_panel_with_a_website_links_to_it():
    body = _panel(_view(event=replace(store_event(1), store_link="https://dragon.test")))
    assert [b.content for b in _link_buttons(body)] == ["Website"]


def test_an_event_without_a_countdown_fee_or_places_has_no_badges_row():
    quiet = replace(
        store_event(1, fee=None, capacity=None), store_link="", starts_at=dt.datetime(2026, 9, 1, tzinfo=MADRID)
    )
    body = _panel(_view(event=quiet))
    assert not any(isinstance(c, ft.Row) and c.spacing == 6 for c in walk(ft.Column(body)))  # the badges row
    assert store_badges(quiet) == []


@pytest.mark.regression
def test_two_stores_on_one_spot_list_in_the_panel(fake_page, services, stocked, wired):
    """Stores in one mall merged at every zoom and no tap reached either panel: the pin zoomed, then did nothing."""
    wired.store_source.returns(
        store_event(1, store_id=7, where=NEAR),
        store_event(4, store_id=30, store_name="Hobby Port", where=NEAR),
    )
    wired.stores.update()
    services.settings.update(lambda s: setattr(s.view.map, "stores", True))
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 12)
    (shared,) = store_markers(view)
    fake_page.run_task.reset_mock()
    tap(shared)
    fake_page.run_task.assert_not_called()
    rows = [c for c in walk(view._panel) if isinstance(c, ft.ListTile)]
    assert len(rows) == 2 and "2 venues at this spot" in texts(view._panel)
    next(r for r in rows if "Hobby Port" in r.title.value).on_click(None)
    assert view._selected_store == 30 and "Hobby Port" in texts(view._panel)
