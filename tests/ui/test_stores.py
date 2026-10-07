#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.542042
Revised: 2026/10/06 11:06:26.542042

Stores tab and the Store events settings section, built on real data.
"""

import datetime as dt
from types import SimpleNamespace

import flet as ft
import pytest

from bounty_board.domain.alerts import AlertKind
from bounty_board.domain.pricing import Money
from bounty_board.ui.views.alerts import ICONS
from bounty_board.ui.views.settings import SettingsView
from bounty_board.ui.views.stores import StoresView
from tests.fakes import HOME, MADRID, TOWN, store_event
from tests.ui.conftest import texts, walk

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


def _stars(view):
    return [
        c
        for c in walk(view.control)
        if isinstance(c, ft.IconButton) and c.icon in (ft.Icons.STAR, ft.Icons.STAR_BORDER)
    ]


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
    for badge in ("€6 entry", "Free", "16 places", "LOTTERY", "CHANGED", "22 km", "1.3 km", "in 6d"):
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


def test_star_marks_a_favourite_and_filter_shows_only_those(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    hobby_star = _stars(view)[1]
    hobby_star.on_click(None)
    assert services.settings.current.stores.favourite_stores == [30]
    assert [s.icon for s in _stars(view)] == [ft.Icons.STAR_BORDER, ft.Icons.STAR]
    view._favourites.value = True
    view._favourites.on_change(None)
    shown = texts(view.control)
    assert "Hobby Port" in shown and "Dragon Cards" not in shown


def test_card_buttons_open_tcg_plus_maps_and_history(fake_page, services, stocked):
    view = StoresView(fake_page, services)
    view.refresh()
    _button(view, "Open in TCG+").on_click(None)
    _button(view, "Map").on_click(None)
    assert fake_page.run_task.call_count == 2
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
    radius.value = "60"
    radius.on_blur(None)
    assert radius.error and services.settings.current.stores.radius_km == 25
    radius.value = "10"
    radius.on_blur(None)
    assert services.settings.current.stores.radius_km == 10
    fields["Alert within"].value = "0"
    fields["Alert within"].on_blur(None)
    assert services.settings.current.stores.alert_radius_km == 0
    chip = next(c for c in walk(view.control) if isinstance(c, ft.Chip) and c.label == "Hobby Port")
    chip.on_delete(None)
    assert services.settings.current.stores.favourite_stores == []
    assert any("None yet" in t for t in texts(view.control))


def test_settings_switches_save(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    switches = {c.label: c for c in walk(view.control) if isinstance(c, ft.Switch)}
    off = switches["Look up store events near home"]
    off.on_change(SimpleNamespace(control=SimpleNamespace(value=False)))
    assert services.settings.current.stores.enabled is False
    new = switches["Alert about new store events"]
    new.on_change(SimpleNamespace(control=SimpleNamespace(value=False)))
    assert services.settings.current.alerts.new_store_events is False


def test_every_store_alert_kind_has_an_icon():
    store_kinds = [k for k in AlertKind if "store" in k.value]
    assert len(store_kinds) == 6 and all(k in ICONS for k in store_kinds)
