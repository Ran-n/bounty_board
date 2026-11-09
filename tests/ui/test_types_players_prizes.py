#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:04.222719
Revised: 2026/11/08 14:11:52.220625

Tournament type chips (list, map, alert settings), prize pictures, the
Players tab, and copying a player's details while registering.
"""

import asyncio
import datetime as dt
from types import SimpleNamespace
from unittest.mock import MagicMock

import flet as ft
import pytest

from bounty_board.domain.geo import Coordinates, Place
from bounty_board.domain.players import Player, player_field_label
from bounty_board.domain.prizes import PrizePicture, PrizeTier
from bounty_board.ui.shell import TAB_IDS, Shell
from bounty_board.ui.views import phone_country
from bounty_board.ui.views.chip_filter import ALL, ChipFilter
from bounty_board.ui.views.event_bits import prize_table
from bounty_board.ui.views.map import MapView
from bounty_board.ui.views.phone_country import flag_image
from bounty_board.ui.views.players import CHANNEL_COLUMNS, FIELD_COLUMNS, FIELD_ROWS, PlayersView, initials, picked_day
from bounty_board.ui.views.regionals import RegionalsView
from bounty_board.ui.views.settings import SettingsView
from tests.fakes import REG_URL, page, regional
from tests.ui.conftest import texts, walk, zoom_map

STRIP_TITLE = "Mark who's going, or copy details into the registration form"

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
        u.venues.put("Porto, Portugal", Place(Coordinates(41.15, -8.61)), clock())
        u.venues.put("Vigo, Spain", Place(Coordinates(42.24, -8.72)), clock())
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
    chips.toggle(ALL)
    assert chips.selected == frozenset() and chips.saved == []
    chips.toggle(ALL)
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


def test_a_single_picture_dialog_has_no_navigation(fake_page, services, with_cup):
    """Prize pictures open one at a time: no ‹ ›, no "1 / 1" in the caption."""
    view = RegionalsView(fake_page, services)
    view.refresh()
    first(view.control, ft.TextButton, content="Prizes").on_click(None)
    next(c for c in walk(view.control) if isinstance(c, ft.Container) and c.tooltip == "View bigger").on_click(None)
    dialog = shown_picture(fake_page)
    assert not all_of(dialog.content, ft.IconButton) and " / " not in dialog.title.value


def test_register_shows_saved_players_to_copy(fake_page, services, with_cup):
    ana = services.players.add()
    services.players.set_field(ana.id, "first_name", "Ana")
    services.players.set_field(ana.id, "email", "ana@example.com")
    view = RegionalsView(fake_page, services)
    view.refresh()
    first(view.control, ft.FilledTonalButton, content="Register").on_click(None)
    assert STRIP_TITLE in texts(view.control)
    email = next(c for c in walk(view.control) if isinstance(c, ft.Chip) and c.tooltip == "Copy email")
    email.on_click(None)
    assert "Email copied" in fake_page.show_dialog.call_args.args[0].content.value
    close = next(c for c in walk(view.control) if isinstance(c, ft.IconButton) and c.tooltip == "Close")
    close.on_click(None)
    assert STRIP_TITLE not in texts(view.control)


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
    assert STRIP_TITLE in texts(view._panel) and "Unnamed player" in texts(view._panel)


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

    _delete_item(view.control).on_click(None)
    assert "Delete Ana?" in texts(view.control)
    assert not all_of(view.control, ft.PopupMenuButton)  # the ⋮ button hides while confirming
    first(view.control, ft.TextButton, content="Keep").on_click(None)
    assert services.players.all() and all_of(view.control, ft.PopupMenuButton)
    _delete_item(view.control).on_click(None)
    first(view.control, ft.FilledTonalButton, content="Delete").on_click(None)
    assert services.players.all() == []


def _delete_item(control) -> ft.PopupMenuItem:
    menu = first(control, ft.PopupMenuButton, tooltip="More actions")
    return next(i for i in menu.items if i.content == "Delete player…")


def test_delete_is_hidden_until_asked_for(fake_page, services):
    services.players.add()
    view = PlayersView(fake_page, services)
    view.refresh()
    labelled_delete = [c for c in walk(view.control) if getattr(c, "content", None) == "Delete"]
    assert labelled_delete == [] and first(view.control, ft.PopupMenuButton).icon == ft.Icons.MORE_VERT


def test_only_one_card_confirms_at_a_time(fake_page, services):
    ana, bo = services.players.add(), services.players.add()
    services.players.set_field(ana.id, "first_name", "Ana")
    services.players.set_field(bo.id, "first_name", "Bo")
    view = PlayersView(fake_page, services)
    view.refresh()
    _delete_item(view._list.controls[0]).on_click(None)
    _delete_item(view._list.controls[1]).on_click(None)
    shown = texts(view.control)
    assert "Delete Bo?" in shown and "Delete Ana?" not in shown


@pytest.mark.parametrize(
    ("player", "expected"),
    [
        (Player(first_name="Alba", last_name="Lago Abad"), "AL"),
        (Player(first_name="alba"), "A"),
        (Player(last_name="Lago"), "L"),
        (Player(username="·Estrela·"), "E"),
        (Player(), ""),
    ],
)
def test_initials(player, expected):
    assert initials(player) == expected


def _card(services, fake_page, **fields):
    player = services.players.add()
    for name, value in fields.items():
        services.players.set_field(player.id, name, value)
    view = PlayersView(fake_page, services)
    view.refresh()
    return view, view._list.controls[0]


def test_player_card_header_shows_name_username_and_id(fake_page, services):
    _, card = _card(services, fake_page, first_name="Alba", username="·Estrela·", bandai_id="0000123456")
    header = card.content.controls[0]
    assert texts(header) == ["A", "Alba", "·Estrela· · ID 0000123456"]
    assert first(header, ft.CircleAvatar).bgcolor == ft.Colors.PRIMARY_CONTAINER


def test_player_card_header_without_username_or_id_has_no_subline(fake_page, services):
    _, card = _card(services, fake_page, first_name="Alba")
    assert texts(card.content.controls[0]) == ["A", "Alba"]  # no lone "·", no empty line


def test_nameless_player_gets_a_person_icon(fake_page, services):
    _, card = _card(services, fake_page)
    assert first(card, ft.CircleAvatar).content.icon == ft.Icons.PERSON


def test_header_follows_edits(fake_page, services):
    view, card = _card(services, fake_page)
    for label, value in (("First name", "Ana"), ("Username", "ana_l"), ("Player ID", "123")):
        field = first(card, ft.TextField, label=label)
        field.update = lambda: None
        field.value = value
        field.on_blur(None)
    assert {"A", "Ana", "ana_l · ID 123"} <= set(texts(card.content.controls[0]))


def test_fields_sit_in_two_rows_of_four_then_the_alerts_row(fake_page, services):
    _, card = _card(services, fake_page)
    rows = [c for c in card.content.controls[1:] if isinstance(c, ft.ResponsiveRow)]
    *fields, alerts = rows
    labels = [tuple(cell.content.label for cell in row.controls) for row in fields]
    assert labels == [tuple(player_field_label(n) for n in names) for names in FIELD_ROWS]
    *halves, footer = alerts.controls
    channels = [[c.label if isinstance(c, ft.Switch) else c.content.label for c in h.content.controls] for h in halves]
    assert channels == [["Email alerts", "Alert email"], ["Telegram alerts", "Telegram chat ID"]]
    assert all(cell.col == FIELD_COLUMNS for row in fields for cell in row.controls)
    assert all(h.col == CHANNEL_COLUMNS for h in halves) and footer.col == 12
    assert all(f.width is None for f in all_of(card, ft.TextField))


def _cell(card, label) -> ft.Container:
    """The grid cell holding the field labelled ``label``."""
    return next(
        c for c in all_of(card, ft.Container) if isinstance(c.content, ft.TextField) and c.content.label == label
    )


def _flip(card, label, monkeypatch) -> None:
    monkeypatch.setattr(ft.Container, "update", lambda self: None)
    switch = first(card, ft.Switch, label=label)
    switch.value = not switch.value
    switch.on_change(SimpleNamespace(control=switch))


def test_alert_fields_show_only_while_their_switch_is_on(fake_page, services, monkeypatch):
    _, card = _card(services, fake_page)
    email, chat = _cell(card, "Alert email"), _cell(card, "Telegram chat ID")
    assert not email.visible and not chat.visible
    _flip(card, "Telegram alerts", monkeypatch)
    assert chat.visible and not email.visible and services.players.all()[0].telegram_alerts
    _flip(card, "Email alerts", monkeypatch)
    _flip(card, "Telegram alerts", monkeypatch)
    assert email.visible and not chat.visible


def test_alert_email_starts_as_the_players_email_and_follows_it(fake_page, services, monkeypatch):
    _, card = _card(services, fake_page, email="ana@x.test")
    _flip(card, "Email alerts", monkeypatch)
    address = first(card, ft.TextField, label="Alert email")
    assert address.value == "ana@x.test"
    own = first(card, ft.TextField, label="Email")
    own.update = address.update = lambda: None
    own.value = "ana@y.test"
    own.on_blur(None)
    assert address.value == "ana@y.test" and services.players.all()[0].contacts == {"email": "ana@y.test"}
    address.value = "parent@x.test"
    address.on_blur(None)
    own.value = "ana@z.test"
    own.on_blur(None)
    assert address.value == "parent@x.test"  # another address stays put
    assert services.players.all()[0].contacts == {"email": "parent@x.test"}
    address.value = "ANA@Z.test"
    address.on_blur(None)
    assert services.players.all()[0].alert_email == ""  # their Email again: follows it from now on


def _footer_texts(card) -> list[str]:
    """What the alerts row's Send test line shows, empty while it's hidden."""
    footer = [c for c in card.content.controls if isinstance(c, ft.ResponsiveRow)][-1].controls[-1]
    if not footer.visible:
        return []
    return [c.value for c in all_of(footer, ft.Text) if c.visible and c.value]


def test_send_test_shows_while_a_channel_is_on_and_names_what_is_missing(fake_page, services, monkeypatch):
    _, card = _card(services, fake_page)
    assert _footer_texts(card) == []
    _flip(card, "Email alerts", monkeypatch)
    _flip(card, "Telegram alerts", monkeypatch)
    assert _footer_texts(card) == [
        "Email is on but has no address: nothing is sent · Telegram is on but has no chat ID: nothing is sent"
    ]
    chat = first(card, ft.TextField, label="Telegram chat ID")
    chat.update = lambda: None
    chat.value = "77"
    chat.on_blur(None)
    assert _footer_texts(card) == ["Email is on but has no address: nothing is sent"]
    own = first(card, ft.TextField, label="Email")
    own.update = first(card, ft.TextField, label="Alert email").update = lambda: None
    own.value = "ana@x.test"
    own.on_blur(None)
    assert _footer_texts(card) == []  # Send test alone: everything is set


def test_send_test_reports_how_it_went(fake_page, services, wired, monkeypatch):
    _, card = _card(services, fake_page, email="ana@x.test")
    test = first(card, ft.TextButton, content="Send test")
    test.update = lambda: None
    test.on_click(None)
    assert "Nothing to send to" in fake_page.show_dialog.call_args.args[0].content.value
    _flip(card, "Email alerts", monkeypatch)
    test.on_click(None)
    assert fake_page.show_dialog.call_args.args[0].content.value.startswith("Test sent on: Email → ")
    assert not test.disabled


def test_telegram_chat_id_is_checked_and_detected_from_the_last_message(fake_page, services, monkeypatch):
    _, card = _card(services, fake_page)
    _flip(card, "Telegram alerts", monkeypatch)
    chat = first(card, ft.TextField, label="Telegram chat ID")
    chat.update = lambda: None
    chat.value = "@ana"
    chat.on_blur(None)
    assert chat.error == "A chat ID is digits only (a group's starts with -)"
    chat.suffix_icon.on_click(None)  # the fake bot's last message came from chat 5
    assert chat.value == "5" and chat.error is None
    assert services.players.all()[0].contacts == {"telegram": "5"}
    assert services.settings.current.telegram.chat_id == ""  # yours stays as it was


def test_copy_button_is_inside_each_detail_field(fake_page, services):
    _, card = _card(services, fake_page)
    details = {player_field_label(n) for names in FIELD_ROWS for n in names}
    for field in (f for f in all_of(card, ft.TextField) if f.label in details):
        suffix = field.suffix_icon
        if field.label == "Date of birth":
            assert [b.icon for b in suffix.controls] == [ft.Icons.CALENDAR_MONTH, ft.Icons.CONTENT_COPY]
        else:
            assert suffix.icon == ft.Icons.CONTENT_COPY and suffix.tooltip.startswith("Copy ")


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
        u.venues.put("Porto, Portugal", Place(Coordinates(41.15, -8.61)), clock())
    view = MapView(fake_page, services)
    view.refresh()
    zoom_map(view, 6)  # one pin: its tooltip names both types, its label counts the second event
    assert view._markers.markers[0].content.content.tooltip == "Porto · Regional + EGB · 07 NOV · 2 events"
    assert texts(view._markers.markers[0].content) == ["Porto · 07 NOV +1"]


def test_saved_prize_pictures_show_from_disk_and_still_open_online(fake_page, services, with_cup):
    import threading

    with_cup.pictures.fill_missing(threading.Event())
    view = RegionalsView(fake_page, services)
    view.refresh()
    first(view.control, ft.TextButton, content="Prizes").on_click(None)
    thumb = next(c for c in walk(view.control) if isinstance(c, ft.Container) and c.tooltip == "View bigger")
    assert thumb.content.src.startswith("C:/saved/")  # the saved file, by path
    thumb.on_click(None)
    dialog = shown_picture(fake_page)
    assert first(dialog.content, ft.Image).src == thumb.content.src
    dialog.actions[0].on_click(None)
    fake_page.run_task.assert_called_once()  # "Open in browser" still uses the online URL


def _phone_picker(view):
    phone = first(view.control, ft.TextField, label="Phone")
    return phone, phone.prefix_icon.content.controls[0]


def _no_updates(*controls):
    for c in controls:
        c.update = lambda: None


def test_phone_country_picker_sits_inside_the_phone_field(fake_page, services):
    view = PlayersView(fake_page, services)
    services.players.add()
    view.refresh()
    phone, button = _phone_picker(view)
    assert isinstance(button, ft.SubmenuButton) and button.tooltip == "Phone's country"
    assert isinstance(phone.prefix_icon.content, ft.MenuBar)  # top-level: opens on click, not hover
    assert phone.prefix is None and isinstance(button.content.controls[0].content, ft.Icon)
    assert all_of(view.control, ft.Dropdown) == []
    assert all_of(view.control, ft.TextField, label="Phone country code") == []


def test_phone_country_picker_saves_the_country_and_shows_its_code(fake_page, services):
    view = PlayersView(fake_page, services)
    services.players.add()
    view.refresh()
    phone, button = _phone_picker(view)
    search = first(button, ft.TextField)
    rows = first(button, ft.ListView)
    _no_updates(phone, button, search, rows)
    search.value = "canad"
    search.on_change(SimpleNamespace(control=search))
    assert [first(r, ft.Text).value for r in rows.controls] == ["Canada"]
    assert rows.controls[0].close_on_click
    rows.controls[0].on_click(None)
    assert services.players.all()[0].phone_country == "CA"
    assert phone.prefix == "+1 " and phone.error is None
    assert isinstance(button.content.controls[0].content, ft.Image)


def test_phone_country_search_is_cleared_when_the_menu_reopens(fake_page, services):
    view = PlayersView(fake_page, services)
    services.players.add()
    view.refresh()
    _, button = _phone_picker(view)
    search = first(button, ft.TextField)
    rows = first(button, ft.ListView)
    _no_updates(search, rows)
    search.value = "spain"
    search.on_change(SimpleNamespace(control=search))
    button.on_open(None)
    assert search.value == "" and len(rows.controls) > 200


def _opened_phone_menu(view, services):
    services.players.add()
    view.refresh()
    phone, button = _phone_picker(view)
    rows = first(button, ft.ListView)
    _no_updates(phone, button, rows)
    button.on_open(None)
    return button, rows


@pytest.fixture
def no_close_grace(monkeypatch):
    monkeypatch.setattr(phone_country, "CLOSE_GRACE", 0)


def test_country_menus_hold_no_rows_until_opened_and_drop_them_on_close(fake_page, services, no_close_grace):
    button, rows = _opened_phone_menu(PlayersView(fake_page, services), services)
    assert len(rows.controls) > 200
    asyncio.run(button.on_close(None))
    assert rows.controls == []


def test_a_click_that_arrives_just_after_the_menu_shuts_still_picks_the_country(fake_page, services):
    """Flutter reports the close before the click that caused it; the row must still be there."""
    button, rows = _opened_phone_menu(PlayersView(fake_page, services), services)
    portugal = next(r for r in rows.controls if first(r, ft.Text).value == "Portugal")

    async def close_then_click():
        closing = asyncio.create_task(button.on_close(None))
        await asyncio.sleep(0)
        assert portugal in rows.controls
        portugal.on_click(None)
        await closing

    asyncio.run(close_then_click())
    assert services.players.all()[0].phone_country == "PT"
    assert rows.controls == []


def test_reopening_a_menu_before_its_rows_go_keeps_them(fake_page, services, monkeypatch):
    monkeypatch.setattr(phone_country, "CLOSE_GRACE", 0.01)
    button, rows = _opened_phone_menu(PlayersView(fake_page, services), services)

    async def close_and_reopen():
        closing = asyncio.create_task(button.on_close(None))
        await asyncio.sleep(0)
        button.on_open(None)
        await closing

    asyncio.run(close_and_reopen())
    assert len(rows.controls) > 200


def test_a_players_page_stays_small_however_many_players(fake_page, services):
    view = PlayersView(fake_page, services)
    for _ in range(5):
        services.players.add()
    view.refresh()
    pickers = [f.prefix_icon for f in all_of(view.control, ft.TextField) if f.prefix_icon is not None]
    assert len(pickers) == 10
    assert all(all_of(first(p, ft.SubmenuButton), ft.ListView)[0].controls == [] for p in pickers)


def test_player_cards_are_reused_until_their_player_changes(fake_page, services):
    view = PlayersView(fake_page, services)
    ana, bo = services.players.add(), services.players.add()
    view.refresh()
    before = list(view._list.controls)
    services.players.set_field(bo.id, "first_name", "Bo")
    view.refresh()
    assert view._list.controls[0] is before[0] and view._list.controls[1] is not before[1]
    view._ask(ana.id)
    assert view._list.controls[0] is not before[0] and view._list.controls[1] is not before[1]


def test_phone_country_flag_is_small_and_not_stretched_by_the_field():
    box = flag_image("ES")
    assert box.alignment == ft.Alignment.CENTER
    assert (box.content.width, box.content.height) == (20, 15)
    assert isinstance(flag_image("").content, ft.Icon)


def test_register_offers_the_full_phone_with_its_dialling_code(fake_page, services, with_cup):
    ana = services.players.add()
    services.players.set_field(ana.id, "phone_country", "ES")
    services.players.set_field(ana.id, "phone", "600 000 000")
    view = RegionalsView(fake_page, services)
    view.refresh()
    first(view.control, ft.FilledTonalButton, content="Register").on_click(None)
    chips = {c.tooltip for c in walk(view.control) if isinstance(c, ft.Chip)}
    assert {"Copy full phone", "Copy phone country code", "Copy phone"} <= chips


# ------------------------------------------------- country and birth date


def test_country_is_picked_from_the_list_not_typed(fake_page, services):
    view = PlayersView(fake_page, services)
    services.players.add()
    view.refresh()
    field = first(view.control, ft.TextField, label="Country")
    button = field.prefix_icon.content.controls[0]
    assert field.read_only and button.tooltip == "Pick the country"
    search = first(button, ft.TextField)
    rows = first(button, ft.ListView)
    _no_updates(field, button, search, rows)
    search.value = "spain"
    search.on_change(SimpleNamespace(control=search))
    assert [t.value for t in all_of(rows.controls[0], ft.Text)] == ["Spain"]  # no dialling code
    rows.controls[0].on_click(None)
    assert services.players.all()[0].country == "Spain"
    assert field.value == "Spain" and field.error is None
    assert isinstance(button.content.controls[0].content, ft.Image)


def test_saved_country_shows_its_flag(fake_page, services):
    ana = services.players.add()
    services.players.set_field(ana.id, "country", "Portugal")
    view = PlayersView(fake_page, services)
    view.refresh()
    button = first(view.control, ft.TextField, label="Country").prefix_icon.content.controls[0]
    assert isinstance(button.content.controls[0].content, ft.Image)


def test_unknown_country_cannot_be_saved(services):
    from bounty_board.application.players import InvalidPlayerField

    ana = services.players.add()
    with pytest.raises(InvalidPlayerField):
        services.players.set_field(ana.id, "country", "Narnia")


def _birth_date(view):
    field = first(view.control, ft.TextField, label="Date of birth")
    field.update = lambda: None
    return field, field.suffix_icon.controls[0]


def test_birth_date_calendar_saves_the_picked_day(fake_page, services):
    view = PlayersView(fake_page, services)
    services.players.add()
    view.refresh()
    field, button = _birth_date(view)
    assert button.tooltip == "Pick from a calendar" and not field.read_only  # typing still works
    button.on_click(None)
    picker = fake_page.show_dialog.call_args.args[0]
    assert isinstance(picker, ft.DatePicker) and picker.value is None
    assert picker.date_picker_mode == ft.DatePickerMode.YEAR and picker.last_date == services.board.today()
    picker.value = dt.datetime(2001, 4, 23)
    picker.on_change(SimpleNamespace(control=picker))
    assert services.players.all()[0].birth_date == "2001-04-23" and field.value == "2001-04-23"


def test_birth_date_calendar_opens_on_the_saved_day(fake_page, services):
    ana = services.players.add()
    services.players.set_field(ana.id, "birth_date", "2001-04-23")
    view = PlayersView(fake_page, services)
    view.refresh()
    _, button = _birth_date(view)
    button.on_click(None)
    picker = fake_page.show_dialog.call_args.args[0]
    assert picker.value == dt.date(2001, 4, 23) and picker.date_picker_mode == ft.DatePickerMode.DAY


def test_birth_date_calendar_ignores_a_bad_typed_date(fake_page, services):
    view = PlayersView(fake_page, services)
    services.players.add()
    view.refresh()
    field, button = _birth_date(view)
    field.value = "23/04/2001"
    button.on_click(None)
    assert fake_page.show_dialog.call_args.args[0].value is None


def test_birth_date_calendar_dismissed_saves_nothing(fake_page, services):
    view = PlayersView(fake_page, services)
    services.players.add()
    view.refresh()
    _, button = _birth_date(view)
    button.on_click(None)
    picker = fake_page.show_dialog.call_args.args[0]
    picker.on_change(SimpleNamespace(control=picker))
    assert services.players.all()[0].birth_date == ""


def test_picked_day_undoes_the_utc_shift():
    local_midnight = dt.datetime(2001, 4, 23).astimezone()
    assert picked_day(local_midnight.astimezone(dt.UTC)) == dt.date(2001, 4, 23)
    assert picked_day(dt.datetime(2001, 4, 23, 0, 0)) == dt.date(2001, 4, 23)
    assert picked_day(dt.date(2001, 4, 23)) == dt.date(2001, 4, 23)
    assert picked_day(None) is None


def test_confirming_a_delete_hides_the_tcg_plus_controls(fake_page, services):
    view, card = _card(services, fake_page)
    assert first(card, ft.FilledTonalButton, content="Sign in to TCG+")
    _delete_item(card).on_click(None)
    header = view._list.controls[0].content.controls[0]
    assert not all_of(header, ft.FilledTonalButton, content="Sign in to TCG+")
    assert all_of(header, ft.FilledTonalButton, content="Delete")


def test_a_prize_panel_with_every_picture_claimed_has_no_more_pictures_section():
    table = (PrizeTier("Champion", ("Promotion Playmat x1",)),)
    gallery = (PrizePicture("Promotion Playmat", ("https://img.test/playmat.webp",)),)
    panel = prize_table(table, gallery, lambda url, caption: None, lambda url: url)
    assert "More pictures" not in texts(panel) and "Champion" in texts(panel)


@pytest.mark.parametrize("typed", ["1800-01-01", "2999-01-01"])
def test_birth_date_calendar_opens_empty_on_a_day_outside_the_allowed_range(fake_page, services, typed):
    view = PlayersView(fake_page, services)
    services.players.add()
    view.refresh()
    field, button = _birth_date(view)
    field.value = typed
    button.on_click(None)
    assert fake_page.show_dialog.call_args.args[0].value is None


def test_a_phone_country_the_player_cannot_have_shows_the_refusal_and_keeps_the_old_code(
    fake_page, services, monkeypatch
):
    from bounty_board.application.players import InvalidPlayerField

    view = PlayersView(fake_page, services)
    services.players.add()
    view.refresh()
    phone, button = _phone_picker(view)
    search, rows = first(button, ft.TextField), first(button, ft.ListView)
    _no_updates(phone, button, search, rows)
    search.value = "canad"
    search.on_change(SimpleNamespace(control=search))

    def refuse(player_id, name, text):
        raise InvalidPlayerField("not a country we know")

    monkeypatch.setattr(services.players, "set_field", refuse)
    before = phone.prefix
    rows.controls[0].on_click(None)
    assert phone.error == "not a country we know" and phone.prefix == before


def test_a_detected_chat_id_the_player_card_refuses_is_not_announced_as_found(fake_page, services, monkeypatch):
    monkeypatch.setattr(services.notification_setup, "find_telegram_chat", lambda: "@ana")
    _, card = _card(services, fake_page)
    _flip(card, "Telegram alerts", monkeypatch)
    chat = first(card, ft.TextField, label="Telegram chat ID")
    chat.update = lambda: None
    fake_page.show_dialog.reset_mock()
    chat.suffix_icon.on_click(None)
    assert chat.error == "A chat ID is digits only (a group's starts with -)"
    assert "Chat found" not in str(fake_page.show_dialog.call_args)
    assert services.players.all()[0].contacts == {}
