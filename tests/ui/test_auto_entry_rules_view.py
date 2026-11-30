#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 19:17:08.715137
Revised: 2026/11/21 19:17:08.715137

"Enter automatically" on a player's card (rules added, edited and deleted in
place, kept across a restart) and "Enter *name* here every *day*" in a store
event's details, on real data with a fake TCG+ underneath.
"""

import json
from types import SimpleNamespace

import flet as ft
import pytest

from bounty_board.application.ports.settings import tcg_plus_account, tcg_plus_token
from bounty_board.domain.auto_entry_rules import RuleScope
from bounty_board.ui.views.players import PlayersView
from bounty_board.ui.views.stores import StoresView
from tests.fakes import HOME, store_event
from tests.ui.conftest import run_now, texts, walk

pytestmark = pytest.mark.ui


@pytest.fixture
def listed(wired, settings, services, fake_page):
    """Dragon Cards (7) and Hobby Port (30) known from a store check; one player, "ran"."""
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(store_event(1), store_event(2, store_id=30, store_name="Hobby Port"))
    wired.stores.update()
    player = services.players.add().id
    services.players.set_field(player, "username", "ran")
    fake_page.run_task.side_effect = run_now
    return player


def _players(fake_page, services) -> PlayersView:
    view = PlayersView(fake_page, services)
    view.refresh()
    return view


def _button(control, text: str):
    return next(c for c in walk(control) if isinstance(c, ft.TextButton) and c.content == text)


def _chip(control, text: str) -> ft.Chip:
    return next(c for c in walk(control) if isinstance(c, ft.Chip) and c.label == text)


def _added(fake_page, services) -> PlayersView:
    view = _players(fake_page, services)
    _button(view.control, "Add rule").on_click(None)
    return view


def test_add_rule_adds_a_line_that_asks_for_a_day_and_a_type(fake_page, services, listed):
    view = _added(fake_page, services)
    [rule] = services.auto_entry_rules.all()
    assert rule.player_id == listed and rule.scope is RuleScope.FAVOURITES
    assert "Enter automatically" in texts(view.control)
    assert "Pick at least one day and one type" in texts(view.control)
    dropdown = next(c for c in walk(view.control) if isinstance(c, ft.Dropdown))
    keys = [o.key for o in dropdown.options]
    assert keys[:2] == ["favourites", "radius"] and keys[2:] == ["store:7", "store:30"]  # Dragon, Hobby: A-Z
    assert [o.text for o in dropdown.options][1] == "Within 10 km"


def test_ticking_a_type_and_unticking_a_day_saves_at_once(fake_page, services, listed):
    view = _added(fake_page, services)
    _chip(view.control, "Store Tournament").on_select(None)
    _chip(view.control, "Mon").on_select(None)
    [rule] = services.auto_entry_rules.all()
    assert rule.kinds == {"Store Tournament"} and rule.weekdays == set(range(1, 7))
    assert "Pick at least one day and one type" not in texts(view.control)
    assert not _chip(view.control, "Mon").selected and _chip(view.control, "Tue").selected


def test_picking_a_store_makes_it_a_store_rule(fake_page, services, listed):
    view = _added(fake_page, services)
    dropdown = next(c for c in walk(view.control) if isinstance(c, ft.Dropdown))
    dropdown.value = "store:30"
    dropdown.on_select(SimpleNamespace(control=dropdown))
    [rule] = services.auto_entry_rules.all()
    assert rule.scope is RuleScope.STORE and rule.store_id == 30
    dropdown = next(c for c in walk(view.control) if isinstance(c, ft.Dropdown))
    assert dropdown.value == "store:30"


def test_other_says_it_covers_kinds_not_known_yet(fake_page, services, listed):
    view = _added(fake_page, services)
    assert _chip(view.control, "Other").tooltip == "Also arms kinds of events the app doesn't know yet"


def test_delete_removes_the_line(fake_page, services, listed):
    view = _added(fake_page, services)
    delete = next(c for c in walk(view.control) if isinstance(c, ft.IconButton) and c.tooltip == "Delete this rule")
    delete.on_click(None)
    assert services.auto_entry_rules.all() == [] and "Pick at least one day and one type" not in texts(view.control)


def test_rules_are_there_after_a_restart(fake_page, services, listed):
    view = _added(fake_page, services)
    _chip(view.control, "Pre-release").on_select(None)
    again = _players(fake_page, services)
    assert _chip(again.control, "Pre-release").selected


def test_a_failed_save_says_why_and_shows_the_stored_rule(fake_page, services, listed, monkeypatch):
    view = _added(fake_page, services)

    def gone(rule):
        raise KeyError(rule.id)

    monkeypatch.setattr(services.auto_entry_rules, "save", gone)
    _chip(view.control, "Store Tournament").on_select(None)
    fake_page.show_dialog.assert_called()
    assert not _chip(view.control, "Store Tournament").selected


def test_the_store_shortcut_adds_a_weekly_rule(fake_page, services, listed, wired):
    wired.vault.set(tcg_plus_token(listed), "token-1")
    wired.vault.set(tcg_plus_account(listed), json.dumps({"name": "Ran", "id": "bnid-1"}))
    wired.entries._accounts = None
    view = StoresView(fake_page, services)
    view.refresh()
    details = next(c for c in walk(view.control) if isinstance(c, ft.TextButton) and c.content == "Details")
    details.on_click(None)
    _button(view.control, "Enter ran here every Saturday").on_click(None)
    [rule] = services.auto_entry_rules.all()
    assert (rule.scope, rule.store_id, rule.weekdays, rule.kinds) == (
        RuleScope.STORE,
        7,
        {5},
        {"Store Tournament"},
    )
    assert "Rule added for ran" in fake_page.show_dialog.call_args.args[0].content.value
