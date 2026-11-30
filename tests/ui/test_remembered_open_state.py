#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 12:00:00.000000
Revised: 2026/11/15 00:18:51.186306

What the tabs leave open is remembered between runs (open histories, prizes and players on cards, expanded
alerts, the picture picked on a product, the map's camera and open panel) and bounded to what still exists;
the distance picked is kept while there is no home; a rejected setting's error goes when the saved value is
put back; channel names, long messages and the details footer read right.
"""

import dataclasses
import datetime as dt

import flet as ft
import flet_map as fm
import pytest

from bounty_board.application.ports.store import Delivery, NotificationRecord
from bounty_board.domain.alerts import AlertKind
from bounty_board.i18n import t
from bounty_board.ui.formatting import channel_label, remembered, shorten
from bounty_board.ui.views.alerts import AlertsView
from bounty_board.ui.views.map import MapView
from bounty_board.ui.views.products import ProductsView
from bounty_board.ui.views.regionals import RegionalsView
from bounty_board.ui.views.settings.fields import int_setting, text_setting
from bounty_board.ui.views.settings.stores import store_events_section
from bounty_board.ui.views.store_details import EventDetails
from bounty_board.ui.views.stores import StoresView
from bounty_board.ui.views.test_result import show_test_result
from tests.fakes import HOME, START, store_event, store_event_details
from tests.ui.conftest import catalog, texts, walk, zoom_map
from tests.ui.test_views_state_and_map import locate

pytestmark = pytest.mark.ui

LANGUAGES = ("de", "en", "es", "fr", "gl", "it", "ja")


def _save(services, view) -> None:
    services.settings.update(view.save_into)


# ------------------------------------------------------------------ Tournaments


@pytest.mark.regression
def test_open_prizes_players_and_history_on_the_tournaments_tab_are_remembered(fake_page, services, seeded):
    """The cards opened on the Tournaments tab all closed again on the next start."""
    view = RegionalsView(fake_page, services)
    view.refresh()
    ids = sorted(v.id for v in view._views)
    view._toggle(view._expanded, ids[0])
    view._panels.toggle_prizes(ids[1])
    view._panels.show_players(ids[0], True)
    saved = services.settings.current.view.regionals
    assert (saved.expanded, saved.prizes_open, saved.players_open) == ([ids[0]], [ids[1]], [ids[0]])
    again = RegionalsView(fake_page, services)
    assert (again._expanded, again._panels.prizes, again._panels.players) == ({ids[0]}, {ids[1]}, {ids[0]})


@pytest.mark.regression
def test_open_cards_of_tournaments_that_are_gone_are_dropped_when_saving(fake_page, services, seeded):
    """The saved lists must stay bounded by what exists."""
    view = RegionalsView(fake_page, services)
    view.refresh()
    real = view._views[0].id
    view._panels.prizes |= {real, 9999}
    _save(services, view)
    assert services.settings.current.view.regionals.prizes_open == [real]


def test_a_tab_not_read_yet_keeps_what_was_saved(fake_page, services, seeded):
    """Saving every tab's state while one was never opened this run must not empty it."""
    view = RegionalsView(fake_page, services)
    view.refresh()
    view._panels.prizes |= {view._views[0].id}
    _save(services, view)
    fresh = RegionalsView(fake_page, services)  # never refreshed
    _save(services, fresh)
    assert services.settings.current.view.regionals.prizes_open == [view._views[0].id]


@pytest.mark.regression
def test_the_distance_picked_is_kept_while_there_is_no_home(fake_page, services, seeded):
    """The dropdown was forced to "any" while home was unset and that was saved, losing the user's distance."""
    services.settings.update(lambda s: setattr(s.view.regionals, "max_distance_km", 500))
    view = RegionalsView(fake_page, services)
    view.refresh()
    assert view._distance.disabled and view._distance.value == "500"
    assert view._max_distance_km() == 0  # and no distance filter applies without a home
    view._search.value = "x"
    view._search.on_blur(None)
    assert services.settings.current.view.regionals.max_distance_km == 500


# ------------------------------------------------------------------ Stores


@pytest.fixture
def listed(wired, settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(store_event(1), store_event(2, store_id=30, store_name="Hobby Port"))
    wired.stores.update()
    return wired


@pytest.mark.regression
def test_open_store_event_histories_are_remembered_and_bounded(fake_page, services, listed):
    """The histories opened on the Stores tab all closed again on the next start."""
    view = StoresView(fake_page, services)
    view.refresh()
    view._toggle_history(1)
    assert services.settings.current.view.stores.history_open == [1]
    assert StoresView(fake_page, services)._expanded == {1}
    view._expanded.add(9999)
    _save(services, view)
    assert services.settings.current.view.stores.history_open == [1]


# ------------------------------------------------------------------ Alerts


def _record(identifier: int = 1) -> NotificationRecord:
    return NotificationRecord(
        id=identifier,
        created_at=START - dt.timedelta(hours=2),
        kind=AlertKind.NEW_PRODUCT.value,
        title="OP-15 announced",
        body="A new booster.",
        link="",
        read=False,
        deliveries=(Delivery("email → ana #3", False, "timed out"),),
    )


@pytest.fixture
def alert_log(services, monkeypatch):
    log = [_record(1), _record(2)]
    monkeypatch.setattr(services.board, "notifications", lambda: list(log))
    return log


@pytest.mark.regression
def test_expanded_alerts_are_remembered_and_dropped_once_gone(fake_page, services, alert_log):
    """Expanded alerts closed again on the next start."""
    view = AlertsView(fake_page, services)
    view.refresh()
    view._toggle(2)
    assert services.settings.current.view.alerts.open == [2]
    assert AlertsView(fake_page, services)._open == {2}
    alert_log.pop()  # alert 2 pruned from the log
    view.refresh()
    _save(services, view)
    assert services.settings.current.view.alerts.open == []


def test_a_delivery_to_a_player_shows_the_channel_in_words(fake_page, services, alert_log):
    view = AlertsView(fake_page, services)
    view.refresh()
    assert "Email → ana #3 ✗" in texts(view._list.controls[0])


# ------------------------------------------------------------------ Products


@pytest.mark.regression
def test_the_picture_picked_on_a_product_is_remembered(fake_page, services):
    """The big picture went back to the first one on the next start."""
    view = ProductsView(fake_page, services)
    view._open = 5
    view._pick("https://example.test/b.png")
    assert services.settings.current.view.products.picked_picture == "https://example.test/b.png"
    assert ProductsView(fake_page, services)._picked == "https://example.test/b.png"
    view._open = None  # back on the list: nothing to remember
    _save(services, view)
    assert services.settings.current.view.products.picked_picture == ""


# ------------------------------------------------------------------ Map


@pytest.fixture
def placed(services, seeded, uow, clock):
    locate(uow, clock)
    return seeded


@pytest.mark.regression
def test_the_map_camera_and_open_panel_are_remembered(fake_page, services, placed):
    """The map framed every pin again, and closed the panel, on each start."""
    view = MapView(fake_page, services)
    view.refresh()
    first_place = view._places[0]
    view._select(first_place[0].id)
    view._panels.toggle_prizes(first_place[0].id)
    zoom_map(view, 7.5, 41.0, -8.0)
    _save(services, view)
    saved = services.settings.current.view.map
    assert (saved.center_latitude, saved.center_longitude, saved.zoom) == (41.0, -8.0, 7.5)
    assert saved.selected == first_place[0].id and saved.prizes_open == [first_place[0].id]

    again = MapView(fake_page, services)
    again.refresh()
    assert again._selected == first_place[0].id and again._panel.visible
    assert again._map.initial_zoom == 7.5 and again._map.initial_camera_fit is None
    assert (again._map.initial_center.latitude, again._map.initial_center.longitude) == (41.0, -8.0)


def test_without_a_saved_camera_the_map_frames_every_pin(fake_page, services, placed):
    view = MapView(fake_page, services)
    view.refresh()
    assert isinstance(view._map.initial_camera_fit, fm.CameraFit)


def test_a_focused_event_wins_over_the_saved_camera(fake_page, services, placed):
    first_view = MapView(fake_page, services)
    first_view.refresh()
    zoom_map(first_view, 7.5, 41.0, -8.0)
    _save(services, first_view)
    view = MapView(fake_page, services)
    view.focus(first_view._places[1][0].id)
    view.refresh()
    assert view._map.initial_zoom == 11


@pytest.mark.regression
def test_an_open_panel_of_a_tournament_that_is_gone_is_not_restored(fake_page, services, placed):
    services.settings.update(lambda s: setattr(s.view.map, "selected", 9999))
    view = MapView(fake_page, services)
    view.refresh()
    assert view._selected is None and not view._panel.visible


# ------------------------------------------------------------------ settings fields


@pytest.mark.regression
def test_a_rejected_edit_put_back_to_the_saved_value_loses_its_error():
    """commit returned early when the value matched the saved one and left the stale error showing."""
    field = text_setting("Host", "smtp.example.test", lambda text: "no" if "!" in text else None)
    field.update = lambda: None
    field.value = "smtp!"
    field.on_blur(None)
    assert field.error == "no"
    field.value = "smtp.example.test"
    field.on_blur(None)
    assert field.error is None


@pytest.mark.regression
def test_the_store_radius_fields_use_the_catalog_unit(fake_page, services):
    """The fields' suffix was a literal "km" in every language."""
    section = store_events_section(fake_page, services)
    suffixes = [c.suffix for c in walk(section) if isinstance(c, ft.TextField) and c.suffix]
    assert suffixes[:2] == [t("unit.km", value="").strip()] * 2
    assert int_setting("x", 1, 0, 5, lambda n: None).suffix is None


# ------------------------------------------------------------------ words


@pytest.mark.regression
@pytest.mark.parametrize("language", LANGUAGES)
def test_every_language_names_the_delivery_channels(language):
    """Channel ids (toast, email, telegram) were shown raw in every language."""
    names = catalog(language)["channel"]
    assert set(names) == {"toast", "email", "telegram", "players"} and all(names.values())


def test_channel_label_translates_the_channel_and_keeps_where_it_went():
    assert channel_label("email") == "Email"
    assert channel_label("toast") == "Desktop"
    assert channel_label("email → ana #3") == "Email → ana #3"
    assert channel_label("carrier pigeon") == "carrier pigeon"


@pytest.mark.regression
def test_a_test_result_names_the_channels_in_words(fake_page):
    """The test notification said "toast, email" in every language."""
    from bounty_board.application.dispatch import DispatchResult

    deliveries = (Delivery("toast", True, ""), Delivery("telegram", False, "timed out"))
    result = DispatchResult(notification_ids=(), deliveries=deliveries)
    show_test_result(fake_page, result, "nowhere", {})
    assert fake_page.show_dialog.call_args.args[0].content.value == "Some channels failed. Telegram: timed out"


@pytest.mark.regression
@pytest.mark.parametrize(
    ("text", "limit", "cut"),
    [
        ("short", 10, "short"),
        ("The site answered with a very long refusal", 20, "The site answered…"),
        ("The site answered with", 10, "The site…"),
        ("Averyveryverylongword", 8, "Averyve…"),
        ("exactly ten", 11, "exactly ten"),
        ("one two, three", 9, "one two…"),
    ],
)
def test_long_messages_are_cut_at_a_word_with_an_ellipsis(text, limit, cut):
    """[:120] cut translated messages in the middle of a word."""
    assert shorten(text, limit) == cut
    assert len(shorten(text, limit)) <= limit


def test_remembered_ids_are_sorted_and_only_the_existing_ones():
    assert remembered({3, 1, 9}, [1, 2, 3]) == [1, 3]
    assert remembered({3, 1}, None) == [1, 3]
    assert remembered(set(), [1]) == []


@pytest.mark.regression
def test_the_details_footer_leaves_out_the_read_time_when_there_is_none(fake_page, services, listed):
    """It showed "Read at " followed by nothing."""
    details = EventDetails(fake_page, services, lambda: None)
    unread = store_event_details(1)
    assert unread.read_at is None
    assert not any("Read" in s and "at" in s for s in texts(details._footer(1, unread, False)))
    read = dataclasses.replace(unread, read_at=dt.datetime(2026, 10, 4, 12, tzinfo=dt.UTC))
    assert any(s.startswith("Read") for s in texts(details._footer(1, read, False)))
