#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.828162
Revised: 2026/11/15 00:19:06.883073

Remembered filters and tab, the price editor and prizes on cards, the map
(pins, panel, region chips, focus, tiles) and the close-to-tray switch.
"""

import asyncio
from types import SimpleNamespace
from unittest.mock import AsyncMock

import flet as ft
import flet_map as fm
import msgpack
import pytest
from flet.controls.base_control import BaseControl
from flet.controls.object_patch import ObjectPatch
from flet.messaging.protocol import configure_encode_object_for_msgpack

from bounty_board.domain.geo import Coordinates, Place
from bounty_board.domain.pricing import Money, TicketPrice
from bounty_board.ui import themes
from bounty_board.ui.shell import MAP_TAB, TAB_IDS, Shell
from bounty_board.ui.views import regionals as regionals_module
from bounty_board.ui.views.events import EventsView
from bounty_board.ui.views.map import FOCUS_ZOOM, MIN_ZOOM, TILES, MapView
from bounty_board.ui.views.regionals import RegionalsView
from bounty_board.ui.views.settings import SettingsView
from tests.fakes import REG_URL, page, regional
from tests.ui.conftest import texts, walk, zoom_map

pytestmark = pytest.mark.ui


IBERIA = (43.0, -4.6)
"""A camera centre that shows Porto and Bordeaux with their labels at zoom 6."""
PORTO = (41.15, -8.3)
"""A camera centre just east of Porto."""


def first(control, kind, **attrs):
    return next(
        c for c in walk(control) if isinstance(c, kind) and all(getattr(c, k, None) == v for k, v in attrs.items())
    )


def locate(uow, clock):
    with uow() as u:
        u.venues.put("Porto, Portugal", Place(Coordinates(41.15, -8.61)), clock())
        u.venues.put("Bordeaux, France", Place(Coordinates(44.84, -0.58)), clock())
        u.venues.put("Sydney, Australia", Place(Coordinates(-33.87, 151.21)), clock())


def pin_texts(view: MapView) -> list[str]:
    """Pin labels, sorted ("" for a pin whose label was left off)."""
    return sorted(" / ".join(texts(m.content)) for m in view._markers.markers)


def organizer(services, name):
    return next(v for v in services.board.regionals() if v.regional.organizer == name)


def set_price(uow, clock, regional_id, money):
    with uow() as u:
        u.prices.put(regional_id, TicketPrice(money, checked_at=clock()))


# ------------------------------------------------------------ remembered filters


def test_regionals_filters_are_saved_and_restored(fake_page, services, seeded):
    view = RegionalsView(fake_page, services)
    view.refresh()
    first(view.control, ft.Chip, label="Oceania").on_select(None)
    view._past.value = True
    view._past.on_change(None)
    view._search.value = "sydney"
    view._search.on_blur(None)
    saved = services.settings.current.view.regionals
    assert saved.regions == ["Europe", "Oceania"] and saved.show_past and saved.query == "sydney"

    again = RegionalsView(fake_page, services)
    again.refresh()
    assert again._search.value == "sydney" and again._past.value is True
    shown = texts(again.control)
    assert "Sydney, Australia" in shown and "1 of 3 tournaments" in shown


def test_regionals_distance_filter_is_remembered_when_home_is_set(fake_page, services, seeded):
    def set_home(s):
        s.home.label, s.home.latitude, s.home.longitude = "Vigo", 42.24, -8.72

    services.settings.update(set_home)
    view = RegionalsView(fake_page, services)
    view.refresh()
    view._distance.value = "500"
    view._distance.on_select(None)
    assert services.settings.current.view.regionals.max_distance_km == 500
    again = RegionalsView(fake_page, services)
    again.refresh()
    assert again._distance.value == "500"


def test_events_filters_are_saved_and_restored(fake_page, services, seeded):
    view = EventsView(fake_page, services)
    view._search.value = "fest"
    view._search.on_submit(None)
    view._removed.value = True
    view._removed.on_change(None)
    again = EventsView(fake_page, services)
    again.refresh()
    assert again._search.value == "fest" and again._removed.value is True
    assert "Regionals A" not in texts(again.control)


# ---------------------------------------------------------- price and prizes


def test_card_prizes_expand_in_place(fake_page, services, seeded):
    view = RegionalsView(fake_page, services)
    view.refresh()
    first(view.control, ft.TextButton, content="Prizes").on_click(None)
    assert "Promotion Playmat x1" in texts(view.control)
    first(view.control, ft.TextButton, content="Hide prizes").on_click(None)
    assert "Promotion Playmat x1" not in texts(view.control)


def test_cards_offer_no_way_to_type_a_price(fake_page, services, seeded):
    view = RegionalsView(fake_page, services)
    view.refresh()
    assert not any(c.content == "Price" for c in walk(view.control) if isinstance(c, ft.TextButton))


def test_price_badge_shows_only_a_known_price_and_where_it_came_from(fake_page, services, seeded, uow, clock):
    view = RegionalsView(fake_page, services)
    view.refresh()
    assert not any(t.endswith(" entry") for t in texts(view.control))
    set_price(uow, clock, organizer(services, "Soon").id, Money(4000, "EUR"))
    view.refresh()
    badge = next(
        c for c in walk(view.control) if isinstance(c, ft.Container) and c.tooltip and "ticket page" in c.tooltip
    )
    assert badge.content.value == "€40 entry"


# ------------------------------------------------------------------- map


def test_map_pins_are_one_line_of_city_and_day_with_the_rest_in_the_tooltip(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    set_price(uow, clock, organizer(services, "Soon").id, Money(3800, "EUR"))
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6, *IBERIA)
    assert pin_texts(view) == ["", "Bordeaux · 07 NOV", "Porto · 10 OCT"]  # Sydney is off the map: no label
    assert sorted(m.content.content.tooltip for m in view._markers.markers) == [
        "Bordeaux · Regional · 07 NOV",
        "Porto · Regional · 10 OCT · €38",
        "Sydney · Regional · 20 OCT",
    ]
    assert view._status.value == "3 upcoming tournaments on the map"


def test_map_pins_are_cup_dots_without_flags(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6)
    for marker in view._markers.markers:
        assert [c.icon for c in walk(marker.content) if isinstance(c, ft.Icon)] == [ft.Icons.EMOJI_EVENTS]
        assert not any(isinstance(c, ft.Image) for c in walk(marker.content))


def label_box(marker) -> ft.Container:
    return next(c for c in walk(marker.content) if isinstance(c, ft.Container) and isinstance(c.content, ft.Text))


def by_tip(view, start):
    return next(m for m in view._markers.markers if m.content.content.tooltip.startswith(start))


def test_a_label_with_a_dot_on_each_side_is_left_off_until_zoomed_in(fake_page, services, seeded, uow, clock):
    """Crowded venues each keep their dot; no cluster pin hides them."""
    locate(uow, clock)
    with uow() as u:  # Porto between two venues a dot's width or so away at zoom 6
        u.venues.put("Bordeaux, France", Place(Coordinates(41.15, -9.22)), clock())
        u.venues.put("Sydney, Australia", Place(Coordinates(41.15, -8.0)), clock())
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6, *PORTO)
    assert len(view._markers.markers) == 3
    assert pin_texts(view) == ["", "Bordeaux · 07 NOV", "Sydney · 20 OCT"]
    assert label_box(by_tip(view, "Bordeaux")).left == 0  # its right is Porto's dot: it went left
    by_tip(view, "Porto").content.on_tap(None)  # an unlabelled dot still opens its venue
    assert view._panel.visible and "Porto, Portugal" in texts(view._panel)

    fake_page.update.reset_mock()
    zoom_map(view, 9, *PORTO)
    assert pin_texts(view) == ["Bordeaux · 07 NOV", "Porto · 10 OCT", "Sydney · 20 OCT"]
    fake_page.update.assert_called_once()
    zoom_map(view, 9.5, *PORTO)  # no label comes or goes: the window isn't told
    fake_page.update.assert_called_once()


def test_a_label_goes_left_where_its_right_is_taken(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    with uow() as u:  # Bordeaux's venue placed just east of Porto, under Porto's label at zoom 6
        u.venues.put("Bordeaux, France", Place(Coordinates(41.15, -8.0)), clock())
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6, *PORTO)
    assert pin_texts(view) == ["", "Bordeaux · 07 NOV", "Porto · 10 OCT"]
    porto, bordeaux = label_box(by_tip(view, "Porto")), label_box(by_tip(view, "Bordeaux"))
    assert porto.left == 0 and bordeaux.left > 0


def test_a_label_by_the_right_edge_of_the_map_turns_inwards_and_follows_the_camera(
    fake_page, services, seeded, uow, clock
):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    view._on_resize(SimpleNamespace(width=1000, height=560))
    zoom_map(view, 6, 41.15, -8.61)  # Porto mid-map
    assert label_box(by_tip(view, "Porto")).left > 0
    fake_page.update.reset_mock()
    zoom_map(view, 6, 41.15, -18.5)  # panned: Porto ~50 px from the right edge, no room for its label there
    assert label_box(by_tip(view, "Porto")).left == 0
    fake_page.update.assert_called_once()
    zoom_map(view, 6, 41.16, -18.5)  # a small pan that changes nothing: the window isn't told
    fake_page.update.assert_called_once()


def test_labels_wait_for_the_window_to_report_the_camera(fake_page, services, seeded, uow, clock):
    """Before any camera report (a first start, framing every pin) labels are placed as if the map had no edges."""
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    assert view._camera_at is None and "Porto · 10 OCT" in pin_texts(view)


def compact(view):
    """The pins' (latitude, longitude, label texts, tooltip), in drawing order."""
    return [
        (m.coordinates.latitude, m.coordinates.longitude, texts(m.content), m.content.content.tooltip)
        for m in view._markers.markers
    ]


def test_map_zoomed_out_shows_a_pin_on_each_city(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 2)
    pins = compact(view)
    assert sorted((round(lat, 6), round(lon, 6)) for lat, lon, _, _ in pins) == [
        (-33.87, 151.21),
        (41.15, -8.61),
        (44.84, -0.58),
    ]
    assert [tip for *_, tip in pins] == [  # later events first: the soonest is drawn on top
        "Bordeaux · Regional · 07 NOV",
        "Sydney · Regional · 20 OCT",
        "Porto · Regional · 10 OCT",
    ]


def test_map_venues_on_one_spot_share_a_pin_that_zooms_in(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    with uow() as u:  # Bordeaux's venue moved across Porto
        u.venues.put("Bordeaux, France", Place(Coordinates(41.17, -8.63)), clock())
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 2)
    shared = next(m for m in view._markers.markers if "Porto" in m.content.content.tooltip)
    assert texts(shared.content) == ["Porto · 10 OCT +1"]  # the soonest venue's label, counting the other event
    assert (shared.coordinates.latitude, shared.coordinates.longitude) == pytest.approx((41.16, -8.62), abs=1e-3)
    assert shared.content.content.tooltip == "Porto · Regional · 10 OCT\nBordeaux · Regional · 07 NOV"
    view._map.move_to = AsyncMock()
    fake_page.run_task.reset_mock()
    shared.content.on_tap(None)
    asyncio.run(fake_page.run_task.call_args.args[0]())
    assert view._map.move_to.await_args.args[1] >= 3
    assert not view._panel.visible


def test_map_tapping_a_pin_opens_its_panel_and_draws_it_selected_on_top(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 2)
    porto = next(m for m in view._markers.markers if m.content.content.tooltip.startswith("Porto"))
    porto.content.on_tap(None)
    assert view._panel.visible and "Porto, Portugal" in texts(view._panel)
    palette = themes.active()
    last = view._markers.markers[-1]  # the selected pin is drawn on top, in the selected colour, labelled
    assert last.content.content.tooltip.startswith("Porto") and texts(last.content) == ["Porto · 10 OCT"]
    assert any(isinstance(c, ft.Container) and c.bgcolor == palette.fg for c in walk(last.content))


def test_map_zooming_relays_the_pins_without_rebuilding_the_map(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    with uow() as u:  # Bordeaux's venue placed just east of Porto, under Porto's label at zoom 6
        u.venues.put("Bordeaux, France", Place(Coordinates(41.15, -8.0)), clock())
    view = MapView(fake_page, services)
    view.refresh()
    built = view._holder.content
    zoom_map(view, 6, *PORTO)
    assert label_box(by_tip(view, "Porto")).left == 0
    fake_page.update.reset_mock()
    zoom_map(view, 9, *PORTO)  # room on the right now
    assert label_box(by_tip(view, "Porto")).left > 0
    fake_page.update.assert_called_once()
    assert view._holder.content is built


def test_map_shares_one_pin_per_venue(fake_page, services, wired, uow, clock):
    wired.source.pages = [page()]
    wired.source.regionals = {
        REG_URL: [
            regional(organizer="Alpha", date_text="December 5-6, 2026", venue="Utrecht, Netherlands"),
            regional(organizer="Beta", date_text="December 12, 2026", venue="Utrecht, Netherlands"),
        ]
    }
    wired.check.run()
    with uow() as u:
        u.venues.put("Utrecht, Netherlands", Place(Coordinates(52.09, 5.12)), clock())
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6, 52.09, 5.12)
    assert pin_texts(view) == ["Utrecht · 05 DEC +1"]
    assert view._markers.markers[0].content.content.tooltip == "Utrecht · Regional · 05 DEC · 2 events"
    view._markers.markers[0].content.on_tap(None)
    shown = texts(view._panel)
    assert view._panel.visible and "Alpha" in shown and "Beta" in shown


def test_map_panel_opens_expands_prizes_and_closes(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6)
    view._markers.markers[0].content.on_tap(None)
    assert view._panel.visible
    first(view._panel, ft.TextButton, content="Prizes").on_click(None)
    assert "Promotion Playmat x1" in texts(view._panel)
    first(view._panel, ft.IconButton, tooltip="Close").on_click(None)
    assert not view._panel.visible


def test_map_region_chips_are_saved_and_restored(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6, *IBERIA)
    first(view.control, ft.Chip, label="Oceania").on_select(None)
    assert services.settings.current.view.map.regions == ["Europe"]
    europe = ["Bordeaux · 07 NOV", "Porto · 10 OCT"]
    assert pin_texts(view) == europe

    again = MapView(fake_page, services)
    again.refresh()
    zoom_map(again, 6, *IBERIA)
    assert pin_texts(again) == europe
    first(again.control, ft.Chip, label="Oceania").on_select(None)
    assert services.settings.current.view.map.regions is None  # every region again


def test_map_all_chip_clears_and_restores_every_region(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6)
    first(view._regions.control, ft.Chip, label="All").on_select(None)
    assert view._markers.markers == [] and services.settings.current.view.map.regions == []
    first(view._regions.control, ft.Chip, label="All").on_select(None)
    assert len(view._markers.markers) == 3


def test_map_focus_centres_on_one_event_even_outside_the_chips(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    services.settings.update(lambda s: setattr(s.view.map, "regions", ["Europe"]))
    view = MapView(fake_page, services)
    view.focus(organizer(services, "Far").id)
    view.refresh()
    built = view._holder.content
    assert built.initial_zoom == FOCUS_ZOOM and built.initial_camera_fit is None
    assert (built.initial_center.latitude, built.initial_center.longitude) == (-33.87, 151.21)
    assert view._panel.visible and "Sydney, Australia" in texts(view._panel)


def test_show_every_pin_moves_the_live_map_to_frame_every_pin(fake_page, services, seeded, uow, clock):
    """The window keeps a rebuilt map's camera, so the button has to move the map it already shows."""
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.focus(organizer(services, "Far").id)
    view.refresh()
    built = view._holder.content
    view._on_resize(SimpleNamespace(width=1000, height=560))
    fake_page.run_task.reset_mock()
    first(view.control, ft.IconButton, tooltip="Show every pin").on_click(None)
    assert view._holder.content is built
    built.move_to = AsyncMock()
    asyncio.run(fake_page.run_task.call_args.args[0]())
    target, zoom = built.move_to.call_args.args
    assert MIN_ZOOM <= zoom < FOCUS_ZOOM
    assert -33.87 < target.latitude < 44.84 and -8.61 < target.longitude < 151.21


def test_show_every_pin_frames_tighter_on_a_bigger_map(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    view._on_resize(SimpleNamespace(width=600, height=400))
    _, small = view._framing()
    view._on_resize(SimpleNamespace(width=2400, height=1600))
    _, big = view._framing()
    view._on_resize(SimpleNamespace(width=0, height=0))  # not laid out yet: keep the last real size
    assert big > small and view._framing()[1] == big


def test_map_tiles_follow_the_theme_and_credits_hide_behind_a_button(fake_page, services):
    themes.apply(fake_page, "gruvbox_light")
    try:
        view = MapView(fake_page, services)
        view.refresh()
        layers = view._holder.content.layers
        tiles = next(layer for layer in layers if isinstance(layer, fm.TileLayer))
        credits = next(layer for layer in layers if isinstance(layer, fm.RichAttribution))
        assert tiles.url_template == TILES[False][0] and not credits.show_flutter_map_attribution
        assert not any(isinstance(layer, fm.SimpleAttribution) for layer in layers)
        themes.apply(fake_page, "gruvbox_dark")
        view.refresh()
        tiles = next(layer for layer in view._holder.content.layers if isinstance(layer, fm.TileLayer))
        assert tiles.url_template == TILES[True][0]
    finally:
        themes.apply(fake_page, "gruvbox")


def test_map_refresh_keeps_the_camera(fake_page, services, seeded, uow, clock):
    view = MapView(fake_page, services)
    view.refresh()
    built = view._holder.content
    locate(uow, clock)
    view.refresh()  # background lookups found the venues: pins update in place
    assert view._holder.content is built and len(view._markers.markers) == 3


def test_map_zoom_buttons_run_on_the_page_loop(fake_page, services):
    view = MapView(fake_page, services)
    view.refresh()
    first(view.control, ft.IconButton, tooltip="Zoom in").on_click(None)
    fake_page.run_task.assert_called()


def test_map_home_pin(fake_page, services):
    def set_home(s):
        s.home.label, s.home.latitude, s.home.longitude = "Vigo", 42.24, -8.72

    services.settings.update(set_home)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6)
    marker_layers = [layer for layer in view._holder.content.layers if isinstance(layer, fm.MarkerLayer)]
    assert marker_layers[0].markers[0].content.tooltip == "Home: Vigo"
    assert marker_layers[1] is view._markers  # venue pins drawn above home


def test_map_labels_keep_clear_of_home(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6, *PORTO)
    assert label_box(by_tip(view, "Porto")).left > 0

    def set_home(s):  # just east of Porto, under its label
        s.home.label, s.home.latitude, s.home.longitude = "Gondomar", 41.15, -8.4

    services.settings.update(set_home)
    view.refresh()
    assert label_box(by_tip(view, "Porto")).left == 0  # moved left, off home
    assert view._home_layer.markers[0].content.tooltip == "Home: Gondomar"


def test_map_pick_home_by_clicking(fake_page, services, wired, caplog):
    view = MapView(fake_page, services)
    view.refresh()
    tap = SimpleNamespace(coordinates=fm.MapLatitudeLongitude(42.43, -8.64))
    view._on_tap(tap)  # not picking: clicks on the map do nothing
    assert not services.settings.current.home.is_set and not view._cancel_pick.visible
    with caplog.at_level("INFO"):
        view.start_picking()
        view.refresh()
        assert view._status.value.startswith("Click the map") and view._cancel_pick.visible
        view._on_tap(tap)
    home = services.settings.current.home
    assert (home.latitude, home.longitude) == (42.43, -8.64) and home.label.startswith("Map point")
    assert not view._cancel_pick.visible and not view._status.value.startswith("Click the map")
    zoom_map(view, 6)
    assert view._home_layer.markers[0].coordinates == fm.MapLatitudeLongitude(42.43, -8.64)
    assert wired.scheduler._force_stores and not wired.scheduler._force_check  # only the stores are searched again
    fake_page.show_dialog.assert_called()
    assert "home pick on the map started" in caplog.text and "home location picked on the map" in caplog.text


def test_map_pick_home_can_be_cancelled(fake_page, services):
    view = MapView(fake_page, services)
    view.start_picking()
    view.refresh()
    view._cancel_pick.on_click(None)
    view._on_tap(SimpleNamespace(coordinates=fm.MapLatitudeLongitude(1, 2)))
    assert not services.settings.current.home.is_set and not view._cancel_pick.visible
    assert not view._status.value.startswith("Click the map")


def test_map_picking_survives_other_clicks(fake_page, services):
    view = MapView(fake_page, services)
    view.start_picking()
    view.refresh()
    view._stores_chip.on_select(None)
    view.refresh()
    assert view._cancel_pick.visible and view._status.value.startswith("Click the map")


def test_map_corner_has_no_home_button(fake_page, services):
    view = MapView(fake_page, services)
    buttons = view._camera_buttons().content.controls
    assert len(buttons) == 3 and all(isinstance(b, ft.IconButton) for b in buttons)
    assert ft.Icons.ADD_HOME_OUTLINED not in {b.icon for b in buttons}


def test_settings_pick_on_map_opens_the_map_in_picking_mode(fake_page, services):
    shell = Shell(fake_page, services)
    shell.start()
    settings_tab = TAB_IDS.index("settings")
    shell._navigate(SimpleNamespace(control=SimpleNamespace(selected_index=settings_tab)))
    settings = shell._tabs[settings_tab][2]
    first(settings.control, ft.TextButton, content="Pick on map").on_click(None)
    assert shell._rail.selected_index == MAP_TAB and services.settings.current.view.tab == "map"
    assert shell._map._status.value.startswith("Click the map") and shell._map._cancel_pick.visible


def test_settings_without_a_shell_has_no_pick_on_map(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    assert not [c for c in walk(view.control) if isinstance(c, ft.TextButton) and c.content == "Pick on map"]


# ------------------------------------------------------------------ shell


def test_card_map_button_opens_the_map_tab_on_that_event(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    shell = Shell(fake_page, services)
    shell.start()
    first(shell._tabs[0][2].control, ft.TextButton, content="Map").on_click(None)
    assert shell._title.value == "Map" and shell._rail.selected_index == MAP_TAB
    assert shell._map._panel.visible


def test_map_button_on_an_unlocated_venue_falls_back_to_google_maps(fake_page, services, seeded):
    shell = Shell(fake_page, services)
    shell.start()
    first(shell._tabs[0][2].control, ft.TextButton, content="Map").on_click(None)
    assert shell._title.value == "Tournaments"
    assert "Google Maps" in fake_page.show_dialog.call_args.args[0].content.value
    fake_page.run_task.assert_called()


def test_shell_restores_the_last_tab_and_saves_every_filter(fake_page, services, seeded):
    services.settings.update(lambda s: setattr(s.view, "tab", "events"))
    shell = Shell(fake_page, services)
    shell.start()
    events_tab, stores_tab = TAB_IDS.index("events"), TAB_IDS.index("stores")
    assert shell._title.value == "All events" and shell._rail.selected_index == events_tab
    shell._navigate(SimpleNamespace(control=SimpleNamespace(selected_index=MAP_TAB)))
    assert services.settings.current.view.tab == "map"
    shell._tabs[events_tab][2]._search.value = "typed, never left the field"
    shell._tabs[stores_tab][2]._search.value = "dragon"
    services.settings.update(shell.save_into)
    assert services.settings.current.view.events.query == "typed, never left the field"
    assert services.settings.current.view.stores.query == "dragon"


def _send(root, before=None) -> str:
    """What Flet sends the window for ``root`` (all of it the first time, ``before`` None), as Flet works it out."""
    patch, _, _ = ObjectPatch.from_diff(before, root, control_cls=BaseControl)
    message = patch.to_message()
    msgpack.packb(message, default=configure_encode_object_for_msgpack(BaseControl))  # takes Flet's snapshots
    return str(message)


def test_page_updates_skip_hidden_tabs_and_send_their_changes_once_shown(fake_page, services, seeded):
    shell = Shell(fake_page, services)
    shell.start()
    events_tab = TAB_IDS.index("events")
    shell._show_tab(events_tab)
    _send(shell.control)
    shell._show_tab(0)
    _send(shell.control, shell.control)
    hidden = shell._tabs[events_tab][2]
    hidden._search.value = "typed while hidden"
    assert "typed while hidden" not in _send(shell.control, shell.control)  # a hidden tab isn't diffed
    shell._show_tab(events_tab)
    assert "typed while hidden" in _send(shell.control, shell.control)


def test_shell_ignores_an_unknown_saved_tab(fake_page, services):
    services.settings.update(lambda s: setattr(s.view, "tab", "gone"))
    shell = Shell(fake_page, services)
    shell.start()
    assert shell._title.value == "Tournaments"


def test_settings_close_to_tray_switch_saves(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    toggle = next(c for c in walk(view.control) if isinstance(c, ft.Switch) and "tray when I close" in c.label)
    assert toggle.value is False
    toggle.value = True
    toggle.on_change(SimpleNamespace(control=toggle))
    assert services.settings.current.close_to_tray is True


def test_map_camera_move_the_window_never_confirms_is_logged_not_raised(
    fake_page, services, seeded, uow, clock, caplog
):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    view._map.move_to = AsyncMock(side_effect=RuntimeError("Timeout waiting for invoke method listener"))
    view._map.zoom_in = AsyncMock(side_effect=RuntimeError("Timeout waiting for invoke method listener"))
    view.focus(view._places[0][0].id)
    fake_page.run_task.reset_mock()
    view.refresh()
    zoom_in = first(view._camera_buttons(), ft.IconButton, icon=ft.Icons.ADD)
    zoom_in.on_click(None)
    for call in fake_page.run_task.call_args_list:
        asyncio.run(call.args[0]())
    view._map.move_to.assert_awaited_once()
    view._map.zoom_in.assert_awaited_once()
    warnings = [r for r in caplog.records if r.name == "bounty_board.ui.views.map" and r.levelname == "WARNING"]
    assert len(warnings) == 2 and "not confirmed" in warnings[0].getMessage()


def test_map_camera_move_with_no_map_does_nothing(fake_page, services):
    view = MapView(fake_page, services)
    view._camera(AsyncMock())
    asyncio.run(fake_page.run_task.call_args.args[0]())


def _crowd(wired, uow, clock, countries: list[str]):
    """One regional per country, every venue a few metres apart near Porto."""
    venues = [f"Venue {i}, {c}" for i, c in enumerate(countries)]
    wired.source.pages = [page()]
    wired.source.regionals = {
        REG_URL: [
            regional(organizer=f"Org {i}", date_text=f"December {i + 1}, 2026", venue=venue)
            for i, venue in enumerate(venues)
        ]
    }
    wired.check.run()
    with uow() as u:
        for i, (venue, code) in enumerate(zip(venues, countries, strict=True)):
            u.venues.put(venue, Place(Coordinates(41.15 + i * 0.0003, -8.61), code), clock())


def test_a_shared_pin_for_many_venues_lists_the_first_and_counts_the_rest(fake_page, services, wired, uow, clock):
    _crowd(wired, uow, clock, [f"Land {i}" for i in range(9)])
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 2)
    (pin,) = view._markers.markers
    lines = pin.content.content.tooltip.splitlines()
    assert len(lines) == 9 and lines[-1] == "+1 more"


def test_a_shared_pin_labels_the_soonest_venue_and_counts_every_other_event(fake_page, services, wired, uow, clock):
    _crowd(wired, uow, clock, ["PT", "FR", "ES", "IT"])
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6)
    (shared,) = view._markers.markers
    assert texts(shared.content) == ["Venue · 01 DEC +3"]


def test_the_map_buttons_do_nothing_before_the_map_is_built(fake_page, services):
    view = MapView(fake_page, services)
    view._open_cluster([], [])
    view._move_to_focus()
    view._render = lambda: None
    view._fit_all()
    fake_page.run_task.assert_not_called()


def test_a_focus_on_nothing_shown_moves_no_camera(fake_page, services, seeded, uow, clock):
    locate(uow, clock)
    view = MapView(fake_page, services)
    view.refresh()
    fake_page.run_task.reset_mock()
    view._move_to_focus()  # nothing focused: no target
    fake_page.run_task.assert_not_called()


def test_a_past_tournament_is_a_removed_coloured_pin_with_no_countdown_badge(fake_page, services, wired, uow, clock):
    wired.source.pages = [page()]
    wired.source.regionals = {
        REG_URL: [regional(organizer="Past", date_text="August 15-16, 2026", venue="Porto, Portugal")]
    }
    wired.check.run()
    view = MapView(fake_page, services)
    [past] = services.board.regionals()
    assert view._role(past) == "removed"
    block = view._event_block(past, services.board.today())
    assert not any(isinstance(c, ft.Row) and c.spacing == 6 and c.wrap for c in block)  # no badges at all


def test_closing_the_players_strip_on_the_map_panel_remembers_it_closed(fake_page, services, seeded):
    view = MapView(fake_page, services)
    regional_id = organizer(services, "Soon").id
    view._panels.show_players(regional_id, True)
    assert regional_id in view._panels.players
    view._panels.show_players(regional_id, False)
    assert regional_id not in view._panels.players


def test_the_all_chip_selects_every_region_then_clears_them(fake_page, services, seeded):
    view = RegionalsView(fake_page, services)
    view.refresh()
    assert view._selected == {"Europe"}
    first(view._chips, ft.Chip, label="All").on_select(None)
    assert view._selected == {"Europe", "Oceania"}
    first(view._chips, ft.Chip, label="All").on_select(None)
    assert view._selected == set()


def test_the_export_button_saves_the_listed_tournaments_and_a_card_saves_just_its_own(
    fake_page, services, seeded, monkeypatch
):
    saved = []
    monkeypatch.setattr(
        regionals_module, "export_calendar", lambda page, board, views, name: saved.append((views, name))
    )
    view = RegionalsView(fake_page, services)
    view.refresh()
    first(view.control, ft.TextButton, content="Export .ics").on_click(None)
    (listed, name), *_ = saved
    assert name == "tournaments.ics" and [v.regional.organizer for v in listed] == ["Soon", "Later"]
    view._export(listed[:1])
    assert saved[-1][1] == "tournament.ics"
