#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 17:00:05.596642
Revised: 2026/10/19 17:03:34.151825

One tournament card: its badges (removed, new, changed, on now, countdown,
registration opening, distance), its buttons (Register disabled once gone,
Add to calendar without dates, History only after a change) and the panels
it opens.
"""

import datetime as dt
from unittest.mock import MagicMock

import flet as ft
import pytest

from bounty_board.application.board import RECENT, RegionalView
from bounty_board.domain.dates import DateRange
from bounty_board.domain.events import FieldChange
from bounty_board.ui.views.regional_card import CardContext, regional_card
from tests.fakes import START, regional
from tests.ui.conftest import texts, walk

pytestmark = pytest.mark.ui

NOW = START
TODAY = START.date()
OLD = NOW - RECENT - dt.timedelta(days=1)


def _view(**changes) -> RegionalView:
    fields = {
        "id": 7,
        "regional": regional(),
        "span": DateRange(TODAY + dt.timedelta(days=10), TODAY + dt.timedelta(days=11)),
        "first_seen": OLD,
        "removed_at": None,
        "last_changed_at": None,
        "registration_opens_at": None,
        "coordinates": None,
        "distance_km": None,
    }
    return RegionalView(**(fields | changes))


def _ctx(**changes) -> CardContext:
    fields = {
        "now": NOW,
        "today": TODAY,
        "remind_days": 3,
        "open_url": MagicMock(),
        "add_to_calendar": MagicMock(),
        "toggle_history": MagicMock(),
        "history": None,
        "show_on_map": MagicMock(),
        "show_picture": MagicMock(),
        "picture_src": lambda url: url,
        "toggle_prizes": MagicMock(),
        "prizes_open": False,
        "players": [],
        "toggle_going": MagicMock(),
        "show_players": MagicMock(),
        "players_open": False,
        "copy": MagicMock(),
    }
    return CardContext(**(fields | changes))


def _button(card, text):
    return next(c for c in walk(card) if isinstance(c, ft.TextButton | ft.FilledTonalButton) and c.content == text)


def test_a_plain_upcoming_tournament():
    shown = texts(regional_card(_view(), _ctx()))
    assert "REGIONAL" in shown and "in 10d" in shown
    assert not {"NEW", "CHANGED", "REMOVED", "ON NOW"} & set(shown)
    assert not any(
        isinstance(c, ft.TextButton) and c.content == "History" for c in walk(regional_card(_view(), _ctx()))
    )


def test_new_changed_and_removed_badges():
    v = _view(first_seen=NOW - dt.timedelta(hours=1), last_changed_at=NOW, removed_at=NOW)
    card = regional_card(v, _ctx())
    shown = texts(card)
    assert {"NEW", "CHANGED", "REMOVED"} <= set(shown)
    assert _button(card, "Register").disabled
    assert card.opacity is not None and card.opacity < 1  # faded once gone


def test_on_now_instead_of_a_countdown():
    v = _view(span=DateRange(TODAY - dt.timedelta(days=1), TODAY + dt.timedelta(days=1)))
    shown = texts(regional_card(v, _ctx()))
    assert "ON NOW" in shown and not any(s.startswith("in ") for s in shown)


def test_registration_opening_says_opens_or_opened():
    soon = texts(regional_card(_view(registration_opens_at=NOW + dt.timedelta(days=1)), _ctx()))
    assert any(s.startswith("Registration opens ") for s in soon)
    past = texts(regional_card(_view(registration_opens_at=NOW - dt.timedelta(days=1)), _ctx()))
    assert any(s.startswith("Registration opened ") for s in past)


def test_distance_badge():
    assert "120 km" in texts(regional_card(_view(distance_km=120.4), _ctx()))


def test_undated_tournament_cannot_go_in_the_calendar():
    card = regional_card(_view(span=None), _ctx())
    assert _button(card, "Add to calendar").disabled
    assert "?" in texts(card)


def test_history_button_and_panel():
    ctx = _ctx()
    card = regional_card(_view(last_changed_at=OLD), ctx)
    _button(card, "History").on_click(None)
    ctx.toggle_history.assert_called_once_with(7)
    opened = regional_card(_view(last_changed_at=OLD), _ctx(history=[(OLD, FieldChange("venue", "A", "B"))]))
    assert _button(opened, "Hide history")


def test_register_opens_the_form_and_the_players_strip():
    ctx = _ctx()
    _button(regional_card(_view(), ctx), "Register").on_click(None)
    ctx.open_url.assert_called_once_with("https://reg.test/1")
    ctx.show_players.assert_called_once_with(7, True)


def test_other_buttons():
    ctx = _ctx()
    v = _view()
    card = regional_card(v, ctx)
    _button(card, "Map").on_click(None)
    _button(card, "Prizes").on_click(None)
    _button(card, "Add to calendar").on_click(None)
    _button(card, "Event page").on_click(None)
    ctx.show_on_map.assert_called_once_with(v)
    ctx.toggle_prizes.assert_called_once_with(7)
    ctx.add_to_calendar.assert_called_once_with(v)
    ctx.open_url.assert_called_once_with(v.regional.page_url)
    assert _button(regional_card(v, _ctx(prizes_open=True)), "Hide prizes")
