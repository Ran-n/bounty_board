#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:04.222719
Revised: 2026/10/05 11:16:15.066251

Tournament type chips (list, map, alert settings), prize pictures, the
Players tab, and copying a player's details while registering.
"""

from types import SimpleNamespace
from unittest.mock import MagicMock

import flet as ft
import pytest

from bounty_board.domain.geo import Coordinates
from bounty_board.ui.shell import TAB_IDS, Shell
from bounty_board.ui.views.chip_filter import ChipFilter
from bounty_board.ui.views.map import MapView
from bounty_board.ui.views.players import PlayersView
from bounty_board.ui.views.regionals import RegionalsView
from bounty_board.ui.views.settings import SettingsView
from tests.fakes import REG_URL, page, regional
from tests.ui.conftest import texts, walk

pytestmark = pytest.mark.ui

CUP_URL = "https://example.test/events/treasure-cup-dec-2026.html"


def first(control, kind, **attrs):
    return next(
        c for c in walk(control) if isinstance(c, kind) and all(getattr(c, k, None) == v for k, v in attrs.items())
    )


def all_of(control, kind, **attrs):
    return [c for c in walk(control) if isinstance(c, kind) and all(getattr(c, k, None) == v for k, v in attrs.items())]


@pytest.fixture
def with_cup(wired, uow, clock):
    wired.source.pages = [page(), page(CUP_URL, title="Treasure Cup December 2026")]
    wired.source.regionals = {
        REG_URL: [regional(organizer="Soon", date_text="October 10, 2026", venue="Porto, Portugal")],
        CUP_URL: [regional(organizer="Shop", date_text="December 12, 2026", venue="Vigo, Spain", page_url=CUP_URL)],
    }
    wired.check.run()
    with uow() as u:
        u.venues.put("Porto, Portugal", Coordinates(41.15, -8.61), clock())
        u.venues.put("Vigo, Spain", Coordinates(42.24, -8.72), clock())
    return wired


# ----------------------------------------------------------- chip filter


def test_chip_filter_all_none_and_back():
    changed = MagicMock()
    chips = ChipFilter(None, changed)
    chips.set_options(["A", "B"])
    assert chips.selected == {"A", "B"} and chips.saved is None
    chips.toggle("B")
    assert chips.selected == {"A"} and chips.saved == ["A"]
    chips.toggle("B")  # every option picked again → "all", so new options show up too
    assert chips.saved is None
    chips.toggle("All")
    assert chips.selected == frozenset() and chips.saved == []
    chips.toggle("All")
    assert chips.saved is None and changed.call_count == 4


def test_chip_filter_ignores_saved_options_that_no_longer_exist():
    chips = ChipFilter(["Gone", "A"], MagicMock())
    chips.set_options(["A", "B"])
    assert chips.selected == {"A"}


# ------------------------------------------------------ tournaments tab


def test_tournaments_type_chips_filter_and_are_remembered(fake_page, services, with_cup):
    view = RegionalsView(fake_page, services)
    view.refresh()
    assert "Vigo, Spain" in texts(view.control) and "TREASURE CUP" in texts(view.control)
    first(view._types.control, ft.Chip, label="Treasure Cup").on_select(None)
    assert "Vigo, Spain" not in texts(view.control)
    assert services.settings.current.view.regionals.types == ["Regional"]
    again = RegionalsView(fake_page, services)
    again.refresh()
    assert "Vigo, Spain" not in texts(again.control) and "Porto, Portugal" in texts(again.control)


def shown_picture(fake_page) -> ft.AlertDialog:
    dialog = fake_page.show_dialog.call_args.args[0]
    assert isinstance(dialog, ft.AlertDialog)
    return dialog


def test_card_prizes_show_pictures_that_open_big_in_app(fake_page, services, with_cup):
    view = RegionalsView(fake_page, services)
    view.refresh()
    first(view.control, ft.TextButton, content="Prizes").on_click(None)
    images = all_of(view.control, ft.Image)
    assert "https://img.test/playmat.webp" in [i.src for i in images]  # matched to "Promotion Playmat x1"
    assert "More pictures" in texts(view.control)  # the pack nobody's item names
    thumb = next(c for c in walk(view.control) if isinstance(c, ft.Container) and c.tooltip == "View bigger")
    thumb.on_click(None)
    dialog = shown_picture(fake_page)
    assert first(dialog.content, ft.Image).src == thumb.content.src
    assert dialog.title.value  # captioned with the prize item
    fake_page.run_task.assert_not_called()  # stays in the app, no browser


def test_picture_viewer_opens_in_browser_and_closes(fake_page, services, with_cup):
    view = RegionalsView(fake_page, services)
    view.refresh()
    first(view.control, ft.TextButton, content="Prizes").on_click(None)
    next(c for c in walk(view.control) if isinstance(c, ft.Container) and c.tooltip == "View bigger").on_click(None)
    dialog = shown_picture(fake_page)
    assert isinstance(dialog.content, ft.InteractiveViewer)  # zoom and pan
    browser, close = dialog.actions
    browser.on_click(None)
    fake_page.run_task.assert_called_once()
    close.on_click(None)
    fake_page.pop_dialog.assert_called_once()


def test_picture_viewer_fits_the_window(fake_page, services, with_cup):
    fake_page.width, fake_page.height = 1200, 900
    view = RegionalsView(fake_page, services)
    view.refresh()
    first(view.control, ft.TextButton, content="Prizes").on_click(None)
    next(c for c in walk(view.control) if isinstance(c, ft.Container) and c.tooltip == "View bigger").on_click(None)
    image = first(shown_picture(fake_page).content, ft.Image)
    assert image.width < 1200 and image.height < 900 and image.fit == ft.BoxFit.CONTAIN


def test_register_shows_saved_players_to_copy(fake_page, services, with_cup):
    ana = services.players.add()
    services.players.set_field(ana.id, "first_name", "Ana")
    services.players.set_field(ana.id, "email", "ana@example.com")
    view = RegionalsView(fake_page, services)
    view.refresh()
    first(view.control, ft.FilledTonalButton, content="Register").on_click(None)
    assert "Copy into the registration form" in texts(view.control)
    email = next(c for c in walk(view.control) if isinstance(c, ft.Chip) and c.tooltip == "Copy email")
    email.on_click(None)
    assert "Email copied" in fake_page.show_dialog.call_args.args[0].content.value
    close = next(c for c in walk(view.control) if isinstance(c, ft.IconButton) and c.tooltip == "Close")
    close.on_click(None)
    assert "Copy into the registration form" not in texts(view.control)


def test_register_without_players_points_to_the_players_tab(fake_page, services, with_cup):
    view = RegionalsView(fake_page, services)
    view.refresh()
    first(view.control, ft.FilledTonalButton, content="Register").on_click(None)
    assert any("Players tab" in t for t in texts(view.control))


# ---------------------------------------------------------------- map


def test_map_type_chips_filter_pins(fake_page, services, with_cup):
    view = MapView(fake_page, services)
    view.refresh()
    assert len(view._markers.markers) == 2
    first(view._types.control, ft.Chip, label="Regional").on_select(None)
    assert len(view._markers.markers) == 1
    assert services.settings.current.view.map.types == ["Treasure Cup"]


def test_map_panel_register_shows_players(fake_page, services, with_cup):
    services.players.add()
    view = MapView(fake_page, services)
    view.refresh()
    view._markers.markers[0].content.on_tap(None)
    first(view._panel, ft.FilledButton, content="Register").on_click(None)
    assert "Copy into the registration form" in texts(view._panel) and "Unnamed player" in texts(view._panel)


def test_map_panel_prize_pictures_open_big_in_app(fake_page, services, with_cup):
    view = MapView(fake_page, services)
    view.refresh()
    view._markers.markers[0].content.on_tap(None)
    first(view._panel, ft.TextButton, content="Prizes").on_click(None)
    thumb = next(c for c in walk(view._panel) if isinstance(c, ft.Container) and c.tooltip == "View bigger")
    thumb.on_click(None)
    assert first(shown_picture(fake_page).content, ft.Image).src == thumb.content.src


# ------------------------------------------------------------ players tab


def test_players_tab_add_edit_validate_copy_and_delete(fake_page, services):
    view = PlayersView(fake_page, services)
    view.refresh()
    assert any("No players yet" in t for t in texts(view.control))
    first(view.control, ft.FilledTonalButton, content="Add player").on_click(None)

    field = first(view.control, ft.TextField, label="Email")
    field.update = lambda: None
    field.value = "not-an-email"
    field.on_blur(None)
    assert field.error and services.players.all()[0].email == ""
    field.value = "ana@example.com"
    field.on_submit(None)
    assert field.error is None and services.players.all()[0].email == "ana@example.com"

    name = first(view.control, ft.TextField, label="First name")
    name.update = lambda: None
    name.value = "Ana"
    name.on_blur(None)
    assert "Ana" in texts(view.control)

    first(view.control, ft.IconButton, tooltip="Copy email").on_click(None)
    assert "Email copied" in fake_page.show_dialog.call_args.args[0].content.value
    first(view.control, ft.IconButton, tooltip="Copy phone").on_click(None)
    assert "Phone is empty" in fake_page.show_dialog.call_args.args[0].content.value

    first(view.control, ft.TextButton, content="Delete").on_click(None)
    assert "Delete Ana?" in texts(view.control)
    first(view.control, ft.TextButton, content="Keep").on_click(None)
    assert services.players.all()
    first(view.control, ft.TextButton, content="Delete").on_click(None)
    first(view.control, ft.FilledTonalButton, content="Delete").on_click(None)
    assert services.players.all() == []


def test_background_refresh_leaves_the_players_tab_alone(fake_page, services):
    shell = Shell(fake_page, services)
    shell.start()
    players_tab = TAB_IDS.index("players")
    shell._navigate(SimpleNamespace(control=SimpleNamespace(selected_index=players_tab)))
    view = shell._tabs[players_tab][2]
    before = view._list.controls
    services.players.add()
    shell.refresh()
    assert view._list.controls is before


# ---------------------------------------------------------- alert settings


def test_settings_tournament_type_chips_choose_what_alerts(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    first(view.control, ft.Chip, label="Treasure Cup").on_select(None)
    assert services.settings.current.alerts.tournament_types == ["Regional", "Treasure Cup"]
    first(view.control, ft.Chip, label="Regional").on_select(None)
    assert services.settings.current.alerts.tournament_types == ["Treasure Cup"]


def test_shared_pin_names_every_type_there(fake_page, services, wired, uow, clock):
    egb = "https://example.test/events/treasure-egb.html"
    wired.source.pages = [page(), page(egb, title="Large Scale Extra Grand Battle 2026")]
    wired.source.regionals = {
        REG_URL: [regional(organizer="Main", date_text="November 7-8, 2026", venue="Porto, Portugal")],
        egb: [regional(organizer="Side", date_text="November 7, 2026", venue="Porto, Portugal", page_url=egb)],
    }
    wired.check.run()
    with uow() as u:
        u.venues.put("Porto, Portugal", Coordinates(41.15, -8.61), clock())
    view = MapView(fake_page, services)
    view.refresh()
    view._on_move(SimpleNamespace(camera=SimpleNamespace(zoom=9)))
    assert texts(view._markers.markers[0].content) == ["Porto · Regional + EGB", "from 07 NOV · 2 events"]
