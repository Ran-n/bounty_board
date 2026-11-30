#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.542042
Revised: 2026/11/15 00:19:00.193400

Stores tab and the Store events settings section, built on real data.
"""

import datetime as dt
from dataclasses import replace
from types import SimpleNamespace

import flet as ft
import pytest

from bounty_board import i18n
from bounty_board.domain.alerts import AlertKind
from bounty_board.domain.pricing import Money
from bounty_board.i18n import t
from bounty_board.ui.views.alerts import ICONS
from bounty_board.ui.views.radius_filter import LABEL_WIDTH, RADIUS_STEPS_KM
from bounty_board.ui.views.settings import SettingsView
from bounty_board.ui.views.stores import StoresView, _day_title
from tests.fakes import FAR, HOME, MADRID, TOWN, store_event
from tests.ui.conftest import catalog, needs_windows_fonts, text_width, texts, walk

pytestmark = pytest.mark.ui


@pytest.fixture
def stocked(wired, settings, clock):
    """Two upcoming store events near home (one cancelled), one already over."""
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(
        store_event(1, opens_at=clock.now + dt.timedelta(days=1)),
        store_event(2, store_id=30, store_name="Hobby Port", where=TOWN, fee=Money(0, "EUR"), lottery=True),
        store_event(3, store_name="Dragon Cards", starts_at=dt.datetime(2026, 10, 3, 17, tzinfo=MADRID)),
    )
    wired.stores.update()
    wired.store_source.returns(
        store_event(1, opens_at=clock.now + dt.timedelta(days=1), fee=Money(600, "EUR")),
        store_event(2, store_id=30, store_name="Hobby Port", where=TOWN, fee=Money(0, "EUR"), lottery=True),
    )
    wired.stores.update()
    return wired


def _button(view, text):
    return next(
        c for c in walk(view.control) if isinstance(c, ft.TextButton | ft.FilledTonalButton) and c.content == text
    )


def _store_links(view):
    """Clickable store names, in card order."""
    return [c for c in walk(view.control) if isinstance(c, ft.OutlinedButton) and c.tooltip == t("stores.details_tip")]


def _open_store(view, name):
    next(link for link in _store_links(view) if name in texts(link)).on_click(None)


def _favourite_button(view):
    return next(
        c
        for c in walk(view.control)
        if isinstance(c, ft.OutlinedButton | ft.FilledTonalButton)
        and c.content in ("Add to favourite stores", "Favourite store")
    )


def _chip(view, label):
    return next(c for c in walk(view.control) if isinstance(c, ft.Chip) and c.label == label)


def test_empty_states_explain_what_is_missing(fake_page, services, settings):
    view = StoresView(fake_page, services)
    view.refresh()
    assert any("Set your home location" in t for t in texts(view.control))
    settings.update(lambda s: setattr(s, "home", HOME))
    view.refresh()
    assert any("No store events within 25 km yet" in t for t in texts(view.control))
    settings.update(lambda s: setattr(s.stores, "enabled", False))
    view.refresh()
    assert any("turned off" in t for t in texts(view.control))


def test_cards_show_store_details_grouped_by_day(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    shown = texts(view.control)
    assert "Dragon Cards" in shown and "Hobby Port" in shown
    assert "SATURDAY 10 OCTOBER" in shown  # one day header for both
    assert "2 of 3 store events" in shown  # the past one is hidden
    badges = ("€6 entry", "Free", "16 places", "LOTTERY", "CHANGED", "22 km", "1.3 km", "in 6d", "Store Tournament")
    for badge in badges:
        assert badge in shown, badge
    assert any(t.startswith("Registration opens") for t in shown)


def test_show_past_and_search(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    view._past.value = True
    view._past.on_change(None)
    assert "3 of 3 store events" in texts(view.control)
    assert services.settings.current.view.stores.show_past is True
    view._search.value = "hobby"
    view._search.on_change(None)
    assert "1 of 3 store events" in texts(view.control)


def test_cards_have_no_star_button_only_a_store_link(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    stars = [
        c
        for c in walk(view.control)
        if isinstance(c, ft.IconButton) and c.icon in (ft.Icons.STAR, ft.Icons.STAR_BORDER)
    ]
    assert stars == []
    assert [texts(link)[0] for link in _store_links(view)] == ["Dragon Cards", "Hobby Port"]


def test_store_page_shows_its_details_and_events(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    _open_store(view, "Hobby Port")
    shown = texts(view.control)
    assert not view._filters.visible
    assert "Hobby Port" in shown and "Dragon Cards" not in shown
    assert "Rúa do Príncipe 1, 36202 Vigo" in shown
    for fact in ("1 upcoming event", "22 km", "Store Tournament", "Free", "LOTTERY"):
        assert fact in shown, fact
    assert any("farther than your alert distance (10 km)" in t for t in shown)
    assert _favourite_button(view).content == "Add to favourite stores"
    assert services.settings.current.view.stores.open_store == 30


def test_store_page_lists_past_events_too(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    _open_store(view, "Dragon Cards")
    shown = texts(view.control)
    assert "1 upcoming event" in shown and "1 past event" in shown and "PAST EVENTS" in shown


def test_starring_from_the_store_page_marks_the_store(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    _open_store(view, "Hobby Port")
    _favourite_button(view).on_click(None)
    assert services.settings.current.stores.favourite_stores == [30]
    assert _favourite_button(view).content == "Favourite store"
    assert any("always alert you" in t for t in texts(view.control))
    _favourite_button(view).on_click(None)
    assert services.settings.current.stores.favourite_stores == []


def test_back_returns_to_the_list_with_a_star_on_favourites(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    _open_store(view, "Hobby Port")
    _favourite_button(view).on_click(None)
    back = next(c for c in walk(view.control) if isinstance(c, ft.IconButton) and c.icon == ft.Icons.ARROW_BACK)
    back.on_click(None)
    assert view._filters.visible and services.settings.current.view.stores.open_store is None
    hobby = next(link for link in _store_links(view) if "Hobby Port" in texts(link))
    assert any(isinstance(c, ft.Icon) and c.icon == ft.Icons.STAR for c in walk(hobby))
    view._favourites.value = True
    view._favourites.on_change(None)
    shown = texts(view.control)
    assert "Hobby Port" in shown and "Dragon Cards" not in shown


def test_open_store_is_remembered_and_dropped_once_gone(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    _open_store(view, "Hobby Port")
    again = StoresView(fake_page, services)
    again.refresh()
    assert not again._filters.visible and "1 upcoming event" in texts(again.control)
    services.settings.update(lambda s: setattr(s.view.stores, "open_store", 999))
    gone = StoresView(fake_page, services)
    gone.refresh()
    assert gone._filters.visible and "2 of 3 store events" in texts(gone.control)


def test_alert_note_when_only_favourites_alert(fake_page, services, stocked):
    services.settings.update(lambda s: setattr(s.stores, "alert_radius_km", 0))
    view = StoresView(fake_page, services)
    view.refresh()
    _open_store(view, "Hobby Port")
    assert any("only favourite stores do" in t for t in texts(view.control))


def test_alert_note_when_the_event_type_is_turned_off(fake_page, services, stocked):
    services.settings.update(lambda s: setattr(s.stores, "alert_kinds", ["Pre-release"]))
    view = StoresView(fake_page, services)
    view.refresh()
    _open_store(view, "Dragon Cards")
    assert any("Store Tournament events don't alert you" in t for t in texts(view.control))


def test_settings_store_event_type_chips_sit_with_the_other_alert_settings(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    shown = texts(view.control)

    def at(start: str) -> int:
        return next(i for i, text in enumerate(shown) if text.startswith(start))

    alerts, notifications = shown.index("ALERTS"), shown.index("NOTIFICATIONS")
    tournaments, stores = at("Tournament types that alert you"), at("Store event types that alert you")
    assert alerts < tournaments < stores < notifications
    assert stores == tournaments + 1  # only the tournament type chips in between


def test_settings_store_event_type_chips_toggle_alerts(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    chip = next(c for c in walk(view.control) if isinstance(c, ft.Chip) and c.label == "Pirates Party")
    assert chip.selected
    chip.on_select(None)
    assert "Pirates Party" not in services.settings.current.stores.alert_kinds
    chip = next(c for c in walk(view.control) if isinstance(c, ft.Chip) and c.label == "Pirates Party")
    assert not chip.selected
    chip.on_select(None)
    assert services.settings.current.stores.alert_kinds[-1] == "Pirates Party"


def test_alert_note_when_within_the_alert_distance(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    _open_store(view, "Dragon Cards")
    assert any("within your alert distance (10 km)" in t for t in texts(view.control))


def test_store_page_buttons_open_map_and_website(fake_page, services, stocked):
    shown_on_map = []
    view = StoresView(fake_page, services, show_on_map=shown_on_map.append)
    view.refresh()
    _open_store(view, "Hobby Port")
    _button(view, "Map").on_click(None)
    assert [v.event.store_id for v in shown_on_map] == [30]
    _button(view, "Website").on_click(None)
    assert fake_page.run_task.call_count == 1


def _type_rows(view):
    """The event type menu's rows: (label, count or None, ticked)."""
    rows = view._types._button.controls
    out = []
    for row in rows:
        words = texts(row)
        out.append((words[0], words[1] if len(words) > 1 else None, row.leading.icon == ft.Icons.CHECK_BOX))
    return out


def _type_row(view, label):
    return next(r for r in view._types._button.controls if texts(r)[0] == label)


def _type_button_text(view):
    return texts(view._types._button.content)[0]


@pytest.fixture
def mixed(wired, settings):
    """A store tournament, a Pirates Party and a pre-release near home."""
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(
        store_event(1),
        store_event(2, store_id=30, store_name="Hobby Port", where=TOWN, series="Pirates Party 2026 Vol.3"),
        store_event(3, store_id=31, store_name="Meeple", series="OP-14 Pre-Release Event"),
    )
    wired.stores.update()
    return wired


def test_type_menu_filters_and_is_remembered(fake_page, services, mixed):
    view = StoresView(fake_page, services)
    view.refresh()
    assert not [c for c in walk(view.control) if isinstance(c, ft.Chip)]  # one menu, not a row of chips
    assert _type_rows(view) == [
        ("All", None, True),
        ("Store Tournament", "1", True),
        ("Pre-release", "1", True),
        ("Pirates Party", "1", True),
    ]
    assert _type_button_text(view) == "Type: All"
    _type_row(view, "All").on_click(None)  # none picked
    assert _type_button_text(view) == "Type: None" and "0 of 3 store events" in texts(view.control)
    _type_row(view, "Pirates Party").on_click(None)
    shown = texts(view.control)
    assert "1 of 3 store events" in shown and "Hobby Port" in shown
    assert _type_button_text(view) == "Type: Pirates Party"
    assert services.settings.current.view.stores.types == ["Pirates Party"]
    again = StoresView(fake_page, services)
    again.refresh()
    assert "1 of 3 store events" in texts(again.control) and _type_button_text(again) == "Type: Pirates Party"


def test_type_menu_says_how_many_types_are_picked(fake_page, services, mixed):
    view = StoresView(fake_page, services)
    view.refresh()
    _type_row(view, "Pre-release").on_click(None)
    assert _type_button_text(view) == "Type: 2 of 3"
    assert _type_row(view, "All").leading.icon == ft.Icons.INDETERMINATE_CHECK_BOX
    _type_row(view, "Pre-release").on_click(None)  # every type again: back to "All"
    assert _type_button_text(view) == "Type: All" and services.settings.current.view.stores.types is None


def test_type_menu_rows_stay_open_and_are_changed_in_place(fake_page, services, mixed):
    view = StoresView(fake_page, services)
    view.refresh()
    before = list(view._types._button.controls)
    assert all(not row.close_on_click for row in before)
    _type_row(view, "Pirates Party").on_click(None)
    view.refresh()
    assert all(a is b for a, b in zip(before, view._types._button.controls, strict=True))


def test_type_menu_counts_follow_the_other_filters(fake_page, services, mixed):
    services.stores.toggle_favourite(30)
    view = StoresView(fake_page, services)
    view.refresh()
    view._favourites.value = True
    view._favourites.on_change(None)
    assert _type_rows(view)[1:] == [
        ("Store Tournament", "0", True),
        ("Pre-release", "0", True),
        ("Pirates Party", "1", True),
    ]


def test_a_new_kind_of_event_shows_by_name_and_alerts_as_other(fake_page, services, wired, settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(
        store_event(1),
        store_event(2, store_id=30, store_name="Hobby Port", where=TOWN, series="Girls Cup 2026 Vol.1"),
    )
    wired.stores.update()
    services.settings.update(lambda s: setattr(s.stores, "alert_kinds", ["Store Tournament"]))
    view = StoresView(fake_page, services)
    view.refresh()
    assert [r[0] for r in _type_rows(view)] == ["All", "Store Tournament", "Girls Cup"]
    assert "Girls Cup" in texts(view.control)  # its card's type badge
    _open_store(view, "Hobby Port")
    assert any("Girls Cup events don't alert you" in t for t in texts(view.control))
    services.settings.update(lambda s: setattr(s.stores, "alert_kinds", ["Other"]))
    view.refresh()
    assert not any("Girls Cup events" in t for t in texts(view.control))  # only the distance note is left


def test_search_matches_the_event_type(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    view._search.value = "store tournament"
    view._search.on_change(None)
    assert "2 of 3 store events" in texts(view.control)


def test_card_buttons_open_tcg_plus_maps_and_history(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    _button(view, "Open in TCG+").on_click(None)
    _button(view, "Map").on_click(None)
    _button(view, "Website").on_click(None)
    assert fake_page.run_task.call_count == 2  # the Map button never goes to Google Maps by itself
    _button(view, "History").on_click(None)
    assert any("Entry fee: €5 → €6" in t for t in texts(view.control))
    _button(view, "Hide history").on_click(None)
    assert not any("Entry fee: €5 → €6" in t for t in texts(view.control))


def test_settings_section_saves_radii_and_lists_favourites(fake_page, services, stocked):
    services.stores.toggle_favourite(30)
    view = SettingsView(fake_page, services)
    view.refresh()
    fields = {c.label: c for c in walk(view.control) if isinstance(c, ft.TextField)}
    for field in fields.values():
        field.update = lambda: None  # not on a real page
    radius = fields["Search within"]
    radius.value = "501"
    radius.on_blur(None)
    assert radius.error and services.settings.current.stores.radius_km == 25
    radius.value = "60"  # past the 50 km the TCG+ website offers: the API takes it
    radius.on_blur(None)
    assert not radius.error and services.settings.current.stores.radius_km == 60
    radius.value = "10"
    radius.on_blur(None)
    assert services.settings.current.stores.radius_km == 10
    fields["Alert within"].value = "0"
    fields["Alert within"].on_blur(None)
    assert services.settings.current.stores.alert_radius_km == 0
    for row in (c for c in walk(view.control) if isinstance(c, ft.Row)):
        row.update = lambda: None  # not on a real page
    chip = next(c for c in walk(view.control) if isinstance(c, ft.Chip) and c.label == "Hobby Port")
    chip.on_delete(None)
    assert services.settings.current.stores.favourite_stores == []
    assert any("None yet" in t for t in texts(view.control))


def test_a_new_radius_in_settings_is_the_stores_tabs_again(fake_page, services):
    services.settings.update(lambda s: setattr(s.view.stores, "radius_km", 150))
    view = SettingsView(fake_page, services)
    view.refresh()
    radius = next(c for c in walk(view.control) if isinstance(c, ft.TextField) and c.label == "Search within")
    radius.update = lambda: None
    radius.value = "40"
    radius.on_blur(None)
    current = services.settings.current
    assert current.stores.radius_km == 40 and current.view.stores.radius_km is None


def _slider(view):
    return next(c for c in walk(view.control) if isinstance(c, ft.Slider))


def _slide_to(view, km, *, let_go=True):
    slider = _slider(view)
    slider.value = view._radius._steps.index(km)
    slider.on_change(None)
    if let_go:
        slider.on_change_end(None)


def _reset_button(view):
    return next(c for c in walk(view.control) if isinstance(c, ft.IconButton) and c.icon == ft.Icons.RESTART_ALT)


@pytest.fixture
def around(wired, settings, clock):
    """Events 1.3, 22 and 127 km from home, all stored by a search that reached far enough."""
    settings.update(lambda s: setattr(s, "home", HOME))
    settings.update(lambda s: setattr(s.view.stores, "radius_km", 150))
    wired.store_source.returns(
        store_event(1), store_event(2, store_id=30, store_name="Hobby Port", where=TOWN), store_event(3, where=FAR)
    )
    wired.stores.update()
    settings.update(lambda s: setattr(s.view.stores, "radius_km", None))
    return wired


def _listed(view):
    return [v.event.id for v in view.visible()]


def test_the_radius_slider_filters_the_list_as_it_moves(fake_page, services, around):
    view = StoresView(fake_page, services)
    view.refresh()
    assert _listed(view) == [1, 2] and "Within 25 km" in texts(view.control)
    _slide_to(view, 10, let_go=False)
    assert _listed(view) == [1] and "Within 10 km" in texts(view.control)
    assert services.settings.current.view.stores.radius_km is None  # saved only once let go
    _slide_to(view, 150, let_go=False)
    assert _listed(view) == [1, 2, 3]


def test_letting_go_of_the_slider_remembers_the_radius_and_the_reset_forgets_it(fake_page, services, around):
    view = StoresView(fake_page, services)
    view.refresh()
    assert _reset_button(view).disabled  # on the radius in settings already
    _slide_to(view, 10)
    assert services.settings.current.view.stores.radius_km == 10
    reset = _reset_button(view)
    assert not reset.disabled and reset.tooltip == "Back to 25 km, the radius in Settings"
    again = StoresView(fake_page, services)  # a new run
    again.refresh()
    assert _listed(again) == [1] and "Within 10 km" in texts(again.control)
    _reset_button(again).on_click(None)
    assert services.settings.current.view.stores.radius_km is None and _listed(again) == [1, 2]
    assert _reset_button(again).disabled


def test_sliding_back_onto_the_radius_in_settings_forgets_the_pick(fake_page, services, around):
    view = StoresView(fake_page, services)
    view.refresh()
    _slide_to(view, 50)
    _slide_to(view, 25)
    assert services.settings.current.view.stores.radius_km is None


def test_the_slider_has_a_stop_on_a_radius_typed_in_settings(fake_page, services, around):
    services.settings.update(lambda s: setattr(s.stores, "radius_km", 42))
    view = StoresView(fake_page, services)
    view.refresh()
    assert 42 in view._radius._steps and "Within 42 km" in texts(view.control)


def test_widening_past_the_area_searched_searches_tcg_plus_at_once(fake_page, services, wired, settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(store_event(1), store_event(3, where=FAR))
    wired.stores.update()  # 25 km around home
    view = StoresView(fake_page, services)
    view.refresh()
    assert _listed(view) == [1]
    _slide_to(view, 10)
    assert not wired.scheduler.checking_stores  # already searched
    _slide_to(view, 150)
    assert wired.scheduler.checking_stores and view._searching.visible and "Searching TCG+…" in texts(view.control)
    wired.scheduler.run_once()  # the worker thread's next turn
    assert wired.store_source.searches[-1][1] == 150
    view.refresh()  # the scheduler's listeners refresh the open tab
    assert _listed(view) == [1, 3] and not view._searching.visible


def test_widening_without_a_home_or_with_store_events_off_searches_nothing(fake_page, services, wired, settings):
    view = StoresView(fake_page, services)
    view.refresh()
    _slide_to(view, 150)
    settings.update(lambda s: setattr(s, "home", HOME))
    settings.update(lambda s: setattr(s.stores, "enabled", False))
    _slide_to(view, 300)
    assert not wired.scheduler.checking_stores and wired.store_source.searches == []


def test_the_empty_list_names_the_radius_on_the_slider(fake_page, services, settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    settings.update(lambda s: setattr(s.view.stores, "radius_km", 75))
    view = StoresView(fake_page, services)
    view.refresh()
    assert any("No store events within 75 km" in t for t in texts(view.control))


def test_settings_switches_save(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    switches = {c.label: c for c in walk(view.control) if isinstance(c, ft.Switch)}
    off = switches["Look up store events near home"]
    off.on_change(SimpleNamespace(control=SimpleNamespace(value=False)))
    assert services.settings.current.stores.enabled is False
    new = switches["New store events near me"]
    new.on_change(SimpleNamespace(control=SimpleNamespace(value=False)))
    assert services.settings.current.alerts.new_store_events is False


def test_every_store_alert_kind_has_an_icon():
    store_kinds = [k for k in AlertKind if "store" in k.value]
    assert len(store_kinds) == 6 and all(k in ICONS for k in store_kinds)


@pytest.mark.regression
@needs_windows_fonts
@pytest.mark.parametrize("language", sorted(i18n.LANGUAGES))
def test_the_radius_label_fits_on_one_line_in_every_language(language):
    """ "A menos de 500 km" (es, gl) used to be wider than its 100 px label and wrap under the slider."""
    text = catalog(language)["stores"]["radius"]
    assert max(text_width(language, text.format(km=km), 13) for km in RADIUS_STEPS_KM) <= LABEL_WIDTH


@pytest.fixture
def quiet(wired, settings):
    """A store event with no website and no known position, seen long before (so neither new nor changed)."""
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(replace(store_event(1, where=None), store_link=""))
    wired.stores.update()
    return wired


def _website_buttons(view):
    return [c for c in walk(view.control) if isinstance(c, ft.TextButton) and c.content == "Website"]


def test_a_store_without_a_website_or_position_has_neither_on_its_card_or_page(fake_page, services, quiet):
    view = StoresView(fake_page, services)
    view.refresh()
    assert not _website_buttons(view)
    _open_store(view, "Dragon Cards")
    assert not _website_buttons(view)
    assert not [c for c in walk(view.control) if isinstance(c, ft.Container) and c.tooltip == "Distance from home"]


def test_the_new_badge_goes_after_a_week(fake_page, services, stocked, clock):
    view = StoresView(fake_page, services)
    view.refresh()
    _open_store(view, "Dragon Cards")
    assert "NEW" in texts(view.control)
    clock.advance(days=8)  # the event is over by now, and its store page still lists it
    view.refresh()
    assert "Past events" in [t.capitalize() for t in texts(view.control)] and "NEW" not in texts(view.control)


def test_days_are_named_today_and_tomorrow_then_by_weekday():
    today = dt.date(2026, 10, 4)
    assert _day_title(today, today) == "Today · Sun 04 Oct"
    assert _day_title(today + dt.timedelta(days=1), today) == "Tomorrow · Mon 05 Oct"
    assert _day_title(today + dt.timedelta(days=2), today) == "Tuesday 06 October"
