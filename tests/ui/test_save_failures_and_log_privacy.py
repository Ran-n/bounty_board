#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:40:50.511845
Revised: 2026/11/15 00:18:53.763373

Map, Stores and Settings handlers that write settings survive a failed write with a message; the map follows
every palette; links are logged by host only.
"""

import logging
from unittest.mock import MagicMock

import flet as ft
import flet_map as fm
import pytest

from bounty_board.application.player_alerts import DELIVERY_ARROW, RECIPIENT_SEPARATOR
from bounty_board.ui import formatting, themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.map import MapView
from bounty_board.ui.views.settings.stores import store_events_section
from bounty_board.ui.views.stores import StoresView
from tests.ui.conftest import texts, walk

pytestmark = pytest.mark.ui

DENIED = PermissionError(13, "Access is denied")


def boom(*_a, **_k):
    raise DENIED


def shown(fake_page):
    return texts(fake_page.show_dialog.call_args.args[0])


def tap(lat=42.43, lon=-8.64):
    return MagicMock(coordinates=fm.MapLatitudeLongitude(lat, lon))


@pytest.mark.regression
@pytest.mark.parametrize(
    "act",
    [
        pytest.param(lambda view: view._select(None), id="select"),
        pytest.param(lambda view: view._select_store(None), id="select-store"),
        pytest.param(lambda view: view._filters_changed(), id="filters"),
        pytest.param(lambda view: view._panels.toggle_prizes(1), id="prizes"),
        pytest.param(lambda view: view._panels.show_players(1, True), id="players"),
    ],
)
def test_map_handlers_survive_a_failed_settings_write(fake_page, services, seeded, monkeypatch, caplog, act):
    """A failed write raised into Flet with no message for the user."""
    view = MapView(fake_page, services)
    view.refresh()
    monkeypatch.setattr(services.settings, "update", boom)
    with caplog.at_level(logging.ERROR, logger="bounty_board.ui.toolkit"):
        act(view)
    assert shown(fake_page)
    assert any("could not save the settings" in r.message for r in caplog.records)


def test_a_failed_home_save_still_ends_picking_and_says_so(fake_page, services, wired, monkeypatch, caplog):
    """The map stayed in picking mode when saving the picked home raised."""
    view = MapView(fake_page, services)
    view.refresh()
    view.start_picking()
    monkeypatch.setattr(services.geocoding, "set_home_at", boom)
    with caplog.at_level(logging.ERROR, logger="bounty_board.ui.views.map"):
        view._on_tap(tap())
    assert not view._picking_home and not view._cancel_pick.visible
    assert shown(fake_page)
    assert not wired.scheduler._force_stores
    errors = [r for r in caplog.records if r.name == "bounty_board.ui.views.map" and r.levelno >= logging.ERROR]
    assert len(errors) == 1


def test_a_home_save_that_works_still_confirms(fake_page, services, wired):
    view = MapView(fake_page, services)
    view.refresh()
    view.start_picking()
    view._on_tap(tap())
    assert not view._picking_home
    assert services.settings.current.home.latitude == pytest.approx(42.43)
    assert len(shown(fake_page)) == 1


@pytest.mark.regression
def test_map_favourite_toggle_failure_is_shown(fake_page, services, seeded, monkeypatch, caplog):
    """A failed favourite write raised out of the click handler unseen."""
    view = MapView(fake_page, services)
    view.refresh()
    monkeypatch.setattr(services.stores, "toggle_favourite", boom)
    with caplog.at_level(logging.ERROR, logger="bounty_board.ui.views.store_bits"):
        view._toggle_favourite(7)
    assert shown(fake_page)
    assert len([r for r in caplog.records if r.name == "bounty_board.ui.views.store_bits"]) == 1


@pytest.mark.regression
def test_stores_tab_favourite_failure_is_shown(fake_page, services, monkeypatch, caplog):
    """A failed favourite write raised out of the click handler unseen."""
    view = StoresView(fake_page, services)
    monkeypatch.setattr(services.stores, "toggle_favourite", boom)
    with caplog.at_level(logging.ERROR, logger="bounty_board.ui.views.store_bits"):
        view._toggle_favourite(7)
    assert shown(fake_page)
    assert len([r for r in caplog.records if r.name == "bounty_board.ui.views.store_bits"]) == 1


def test_stores_tab_favourite_toggle_works(fake_page, services):
    view = StoresView(fake_page, services)
    view._toggle_favourite(7)
    assert services.settings.current.stores.favourite_stores == [7]
    fake_page.show_dialog.assert_not_called()


@pytest.mark.regression
def test_settings_remove_favourite_failure_is_shown_and_keeps_the_chip(fake_page, services, monkeypatch, caplog):
    """A failed favourite write raised out of the chip's delete handler unseen."""
    services.stores.toggle_favourite(7)
    section = store_events_section(fake_page, services)
    chip = next(c for c in walk(section) if isinstance(c, ft.Chip))
    monkeypatch.setattr(services.stores, "toggle_favourite", boom)
    with caplog.at_level(logging.ERROR, logger="bounty_board.ui.views.store_bits"):
        chip.on_delete(None)
    assert shown(fake_page)
    assert services.settings.current.stores.favourite_stores == [7]
    assert len([r for r in caplog.records if r.name == "bounty_board.ui.views.store_bits"]) == 1


def test_settings_remove_favourite_works(fake_page, services):
    services.stores.toggle_favourite(7)
    section = store_events_section(fake_page, services)
    for row in (c for c in walk(section) if isinstance(c, ft.Row)):
        row.update = lambda: None  # not on a real page
    next(c for c in walk(section) if isinstance(c, ft.Chip)).on_delete(None)
    assert services.settings.current.stores.favourite_stores == []


@pytest.mark.regression
def test_switching_between_two_dark_palettes_rebuilds_the_map(fake_page, services, seeded):
    """The map kept the old background and credits colours: it rebuilt only when dark/light flipped."""
    themes.apply(fake_page, "gruvbox_dark")
    try:
        view = MapView(fake_page, services)
        view.refresh()
        first = view._holder.content
        view.refresh()
        assert view._holder.content is first  # same palette: kept (a rebuild reloads every tile)
        palette = themes.apply(fake_page, "nord")
        assert palette.dark
        view.refresh()
        assert view._holder.content is not first
        assert view._holder.content.bgcolor == palette.surface
    finally:
        themes.apply(fake_page, "gruvbox")


def test_the_delivery_constants_are_the_applications(fake_page):
    assert formatting.DELIVERY_ARROW is DELIVERY_ARROW
    assert formatting.RECIPIENT_SEPARATOR is RECIPIENT_SEPARATOR


@pytest.mark.parametrize(
    ("url", "origin"),
    [
        ("https://www.google.com/maps/search/?q=Rua+X+12", "https://www.google.com"),
        ("http://[bad", "<unparsable link>"),
        ("-flag", "?://?"),
        ("file:///c:/secret", "file://?"),
    ],
)
def test_link_origin_keeps_scheme_and_host_only(url, origin):
    assert tk.link_origin(url) == origin


@pytest.mark.regression
def test_links_are_logged_by_host_only(fake_page, services, caplog):
    """Every opened link and every refused one was logged whole, venue address included."""
    secret = "Rua+Secreta+12"
    with caplog.at_level(logging.DEBUG, logger="bounty_board.ui.toolkit"):
        tk.open_url(fake_page, services.browsers, f"https://maps.test/search?q={secret}")
        tk.open_url(fake_page, services.browsers, f"file:///{secret}")
    assert caplog.records
    assert secret not in caplog.text
    assert "maps.test" in caplog.text
