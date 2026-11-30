#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:22.974634
Revised: 2026/11/15 02:47:42.994003

Map tab: camera and label clipping, venues that zooming cannot pull apart, remembered
panels, home picking, tile errors and re-laying pins without re-reading the data.
"""

import logging
from unittest.mock import MagicMock

import flet as ft
import flet_map as fm
import pytest

from bounty_board.domain.geo import Coordinates, Place
from bounty_board.ui import themes
from bounty_board.ui.views.map import FOCUS_ZOOM, MAX_ZOOM, MapView, _located
from bounty_board.ui.views.map_clusters import project, unproject
from tests.ui.conftest import texts, walk, zoom_map

pytestmark = pytest.mark.ui

SYDNEY = (-33.87, 151.21)


def locate(uow, clock, bordeaux=(44.84, -0.58)):
    with uow() as u:
        u.venues.put("Porto, Portugal", Place(Coordinates(41.15, -8.61)), clock())
        u.venues.put("Bordeaux, France", Place(Coordinates(*bordeaux)), clock())
        u.venues.put("Sydney, Australia", Place(Coordinates(*SYDNEY)), clock())


def pin_texts(view):
    return sorted(" / ".join(texts(m.content)) for m in view._markers.markers)


def regional_id(services, city):
    return next(v.id for v in services.board.regionals() if v.city.startswith(city))


def porto_pins(view):
    return [m for m in view._markers.markers if "Porto" in m.content.content.tooltip]


def chip(view, label):
    return next(c for c in walk(view.control) if isinstance(c, ft.Chip) and c.label == label)


@pytest.mark.regression
def test_focusing_after_a_saved_camera_clips_labels_to_the_focused_view(fake_page, services, seeded, uow, clock):
    """The map was built on the focused pin but labels were clipped to the saved camera (elsewhere): dropped."""
    locate(uow, clock)

    def saved(s):
        s.view.map.center_latitude, s.view.map.center_longitude, s.view.map.zoom = (*SYDNEY, 6)

    services.settings.update(saved)
    view = MapView(fake_page, services)
    view.focus(regional_id(services, "Porto"))
    view.refresh()
    assert view._camera_at == pytest.approx((41.15, -8.61, FOCUS_ZOOM))
    assert "Porto · 10 OCT" in pin_texts(view)


@pytest.mark.regression
def test_focusing_on_a_built_map_clips_labels_to_where_the_camera_is_sent(fake_page, services, seeded, uow, clock):
    """Until the window reported the move, labels near the focused pin were tested against the old viewport."""
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6, *SYDNEY)
    view.focus(regional_id(services, "Porto"))
    view.refresh()
    assert view._camera_at == pytest.approx((41.15, -8.61, FOCUS_ZOOM)) and view._zoom == FOCUS_ZOOM
    assert "Porto · 10 OCT" in pin_texts(view)


def test_show_every_pin_notes_the_camera_it_sends(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    view._fit_all()
    assert view._camera_at is not None and view._camera_at[2] == view._zoom


@pytest.mark.regression
def test_venues_on_one_spot_list_in_the_panel_instead_of_a_zoom_that_changes_nothing(
    fake_page, services, seeded, uow, clock
):
    """Coincident venues merged at every zoom: a tap zoomed, then did nothing, and neither panel was reachable."""
    locate(uow, clock, bordeaux=(41.15006, -8.61))  # ~15 px apart at the closest zoom, a different place (10 m grid)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, MAX_ZOOM, 41.15, -8.61)
    (shared,) = porto_pins(view)
    fake_page.run_task.reset_mock()
    shared.content.on_tap(None)
    fake_page.run_task.assert_not_called()
    assert view._panel.visible and "2 venues at this spot" in texts(view._panel)
    rows = [c for c in walk(view._panel) if isinstance(c, ft.ListTile)]
    assert [r.title.value for r in rows] == ["Porto · Regional · 10 OCT", "Bordeaux · Regional · 07 NOV"]
    rows[1].on_click(None)  # each row opens that venue's own panel
    assert "Bordeaux, France" in texts(view._panel) and view._chooser is None
    fake_page.show_dialog.assert_not_called()


def test_the_chooser_closes_inline_and_vanishes_with_its_venues(fake_page, services, seeded, uow, clock):
    locate(uow, clock, bordeaux=(41.15006, -8.61))
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, MAX_ZOOM, 41.15, -8.61)
    porto_pins(view)[0].content.on_tap(None)
    next(c for c in walk(view._panel) if isinstance(c, ft.IconButton)).on_click(None)
    assert not view._panel.visible and view._chooser is None
    view._chooser = [("event", 10_000), ("event", 10_001)]  # venues gone since
    view.refresh()
    assert view._chooser is None and not view._panel.visible


@pytest.mark.regression
def test_venues_too_close_for_the_closest_zoom_list_in_the_panel(fake_page, services, seeded, uow, clock):
    """Zooming in to the limit left venues a few pixels apart merged, and the next tap did nothing."""
    locate(uow, clock, bordeaux=(41.15006, -8.61))  # ~15 px apart at the closest zoom
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 5, 41.15, -8.61)
    (shared,) = porto_pins(view)
    fake_page.run_task.reset_mock()
    shared.content.on_tap(None)
    fake_page.run_task.assert_not_called()
    assert view._panel.visible and "2 venues at this spot" in texts(view._panel)


def test_venues_that_zooming_can_split_still_zoom(fake_page, services, seeded, uow, clock):
    locate(uow, clock, bordeaux=(41.17, -8.63))
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 2)
    (shared,) = porto_pins(view)
    fake_page.run_task.reset_mock()
    shared.content.on_tap(None)
    fake_page.run_task.assert_called_once()
    assert not view._panel.visible and view._camera_at[2] >= 3


def test_venues_that_split_at_the_closest_zoom_zoom_there(fake_page, services, seeded, uow, clock):
    locate(uow, clock, bordeaux=(41.15008, -8.61))  # ~20 px apart at the closest zoom
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, MAX_ZOOM - 0.5, 41.15, -8.61)
    (shared,) = porto_pins(view)
    fake_page.run_task.reset_mock()
    shared.content.on_tap(None)
    fake_page.run_task.assert_called_once()
    assert not view._panel.visible and view._camera_at[2] == MAX_ZOOM


@pytest.mark.regression
def test_open_panels_of_a_region_hidden_by_a_chip_are_still_remembered(fake_page, services, seeded, uow, clock):
    """Only the pins on show were kept: a Regional hidden by a chip at quit lost its open prizes and players."""
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    sydney = regional_id(services, "Sydney")
    view._panels.prizes.add(sydney)
    view._panels.players.add(sydney)
    chip(view, "Oceania").on_select(None)
    saved = services.settings.current.view.map
    assert saved.regions == ["Europe"]
    assert sydney in saved.prizes_open and sydney in saved.players_open


def test_open_panels_of_deleted_regionals_are_dropped(fake_page, services, seeded):
    view = MapView(fake_page, services)
    view.refresh()
    view._panels.prizes.add(999_999)
    services.settings.update(view.save_into)
    assert 999_999 not in services.settings.current.view.map.prizes_open


@pytest.mark.regression
def test_picking_home_on_the_map_searches_only_the_stores(fake_page, services, wired):
    """It ran a whole site check just to search store events near the new home."""
    view = MapView(fake_page, services)
    view.refresh()
    view.start_picking()
    view._on_tap(MagicMock(coordinates=fm.MapLatitudeLongitude(42.43, -8.64)))
    assert wired.scheduler._force_stores and not wired.scheduler._force_check


def test_picking_home_with_store_events_off_searches_nothing(fake_page, services, wired):
    services.settings.update(lambda s: setattr(s.stores, "enabled", False))
    view = MapView(fake_page, services)
    view.refresh()
    view.start_picking()
    view._on_tap(MagicMock(coordinates=fm.MapLatitudeLongitude(42.43, -8.64)))
    assert not wired.scheduler._force_stores and not wired.scheduler._force_check


def tile_layers(view):
    return [layer for layer in view._holder.content.layers if isinstance(layer, fm.TileLayer)]


@pytest.mark.regression
def test_failed_tiles_say_so_once_and_log_one_warning(fake_page, services, caplog):
    """Offline, the basemap was blank and nothing said why."""
    view = MapView(fake_page, services)
    view.refresh()
    assert not view._tiles_note.visible
    layers = tile_layers(view)
    assert len(layers) == 2 and all(layer.on_image_error for layer in layers)
    fake_page.update.reset_mock()
    with caplog.at_level(logging.WARNING, logger="bounty_board.ui.views.map"):
        for layer in layers * 5:
            layer.on_image_error()  # one call per failed tile
        layers[0].on_image_error(MagicMock())  # the window passes its event
    assert view._tiles_note.visible and view._tiles_note.value == "Map tiles unavailable: check the connection."
    assert [r.levelno for r in caplog.records] == [logging.WARNING]
    fake_page.update.assert_called_once()


def test_a_rebuilt_map_forgets_the_tile_failure(fake_page, services):
    view = MapView(fake_page, services)
    view.refresh()
    tile_layers(view)[0].on_image_error()
    themes.apply(fake_page, "gruvbox_light")
    try:
        view.refresh()
    finally:
        themes.apply(fake_page, "gruvbox")
    assert not view._tiles_note.visible and not view._tiles_down


@pytest.mark.regression
def test_selecting_a_pin_lays_out_again_without_reading_the_data(fake_page, services, seeded, uow, clock, monkeypatch):
    """Every pin tap re-read the Regionals and store events and grouped them again."""
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 3)
    regionals = MagicMock(wraps=services.board.regionals)
    store_events = MagicMock(wraps=services.board.store_events)
    monkeypatch.setattr(services.board, "regionals", regionals)
    monkeypatch.setattr(services.board, "store_events", store_events)
    next(m for m in view._markers.markers if m.content.content.tooltip.startswith("Porto")).content.on_tap(None)
    assert view._panel.visible
    regionals.assert_not_called()
    store_events.assert_not_called()
    chip(view, "Oceania").on_select(None)
    regionals.assert_not_called()
    assert len(view._markers.markers) == 2
    view.refresh()  # a real refresh still reads
    regionals.assert_called_once()


def test_stores_chip_reads_store_events_when_first_switched_on(fake_page, services, seeded, monkeypatch):
    view = MapView(fake_page, services)
    view.refresh()
    assert view._store_views is None
    store_events = MagicMock(wraps=services.board.store_events)
    monkeypatch.setattr(services.board, "store_events", store_events)
    view._stores_chip.selected = True
    view._stores_chip.on_select(None)
    store_events.assert_called_once()


@pytest.mark.regression
def test_camera_events_reuse_the_entries_until_the_data_selection_or_theme_changes(
    fake_page, services, seeded, uow, clock
):
    """Every camera event rebuilt every entry (formatting and hashing every venue)."""
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 3)
    entries = view._entries()
    zoom_map(view, 4)
    assert view._entries() is entries
    view._select(regional_id(services, "Porto"))
    assert view._entries() is not entries
    entries = view._entries()
    themes.apply(fake_page, "gruvbox_light")
    try:
        assert view._entries() is not entries
    finally:
        themes.apply(fake_page, "gruvbox")


def test_an_unchanged_camera_report_sends_nothing(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6, 43.0, -4.6)
    fake_page.update.reset_mock()
    zoom_map(view, 6, 43.0, -4.6)
    zoom_map(view, 6, 43.0, -4.6)
    fake_page.update.assert_not_called()


def test_selecting_a_pin_never_merges_it_with_a_close_neighbour(fake_page, services, seeded, uow, clock):
    """The grouping radius is the normal dot, so the bigger selected dot does not regroup pins when tapped."""
    x, y = project(41.15, -8.61, 10)
    locate(uow, clock, bordeaux=unproject(x + 17, y, 10))  # a dot apart, less than the selected dot's reach
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 10, 41.15, -8.61)
    assert len(view._markers.markers) == 3
    view._select(regional_id(services, "Porto"))
    assert len(view._markers.markers) == 3


@pytest.mark.regression
def test_the_shared_spot_list_is_remembered_between_runs(fake_page, services, seeded, uow, clock):
    """The list of venues at one spot was the only Map panel not saved: it was gone after a restart."""
    locate(uow, clock, bordeaux=(41.15006, -8.61))
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, MAX_ZOOM, 41.15, -8.61)
    porto_pins(view)[0].content.on_tap(None)
    services.settings.update(view.save_into)
    saved = services.settings.current.view.map
    porto, bordeaux = regional_id(services, "Porto"), regional_id(services, "Bordeaux")
    assert sorted(saved.shared_events) == sorted([porto, bordeaux]) and saved.shared_stores == []
    again = MapView(fake_page, services)
    again.refresh()
    assert again._panel.visible and "2 venues at this spot" in texts(again._panel)


def test_a_saved_shared_spot_list_waits_for_the_pins_and_closing_it_saves_none(fake_page, services, seeded, uow, clock):
    locate(uow, clock, bordeaux=(41.15006, -8.61))
    porto, bordeaux = regional_id(services, "Porto"), regional_id(services, "Bordeaux")
    services.settings.update(lambda s: setattr(s.view.map, "shared_events", [porto, bordeaux]))
    view = MapView(fake_page, services)
    view._render_panel()  # before the pins are read: kept
    assert view._chooser == [("event", porto), ("event", bordeaux)]
    view.refresh()
    next(c for c in walk(view._panel) if isinstance(c, ft.IconButton)).on_click(None)
    services.settings.update(view.save_into)
    assert services.settings.current.view.map.shared_events == []


def test_a_saved_shared_spot_list_of_stores_is_restored_as_stores(fake_page, services):
    services.settings.update(lambda s: setattr(s.view.map, "shared_stores", [7, 8]))
    view = MapView(fake_page, services)
    assert view._chooser == [("store", 7), ("store", 8)]
    services.settings.update(view.save_into)
    assert services.settings.current.view.map.shared_stores == [7, 8]


def test_rebuilt_entries_keep_their_tokens_and_a_repeated_key_in_one_build_shares_one(
    fake_page, services, seeded, uow, clock
):
    """Pin cache keys are built from the tokens: unchanged content must keep its number across a rebuild."""
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    entries = view._entries()
    keys = [e.key for e in entries]
    assert len(set(keys)) == len(keys)
    view._entries_cache = None  # what a data change does
    rebuilt = view._entries()
    assert rebuilt is not entries and [e.key for e in rebuilt] == keys
    spent = view._token_count
    places = len(view._places)
    view._places = [*view._places, view._places[0]]  # the same venue twice in one build
    view._entries_cache = None
    doubled = view._entries()
    assert len(doubled) == len(rebuilt) + 1
    assert doubled[places].key == doubled[0].key and view._token_count == spent


def test_a_venue_without_coordinates_is_refused_by_the_map():
    with pytest.raises(ValueError, match="without coordinates"):
        _located(None)
    assert _located(Coordinates(41.0, -8.0)) == Coordinates(41.0, -8.0)
