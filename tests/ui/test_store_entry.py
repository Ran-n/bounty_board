#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:34.003795
Revised: 2026/10/10 01:54:50.008744

Entering store events per player from the Stores tab and the Map panel, and
each player's TCG+ account row on the Players tab, on real data with a fake
TCG+ underneath.
"""

import asyncio
import datetime as dt
import json
import threading

import flet as ft
import pytest

from bounty_board.application.ports.settings import tcg_plus_account, tcg_plus_token
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store_entries import Area, SignInWindowError
from bounty_board.domain.store_entries import EntryConditions, EntryOutcome, EntryResult
from bounty_board.ui.views.map import MapView
from bounty_board.ui.views.players import PlayersView
from bounty_board.ui.views.stores import StoresView
from tests.fakes import HOME, MADRID, store_event
from tests.ui.conftest import texts, walk

pytestmark = pytest.mark.ui


@pytest.fixture
def listed(wired, settings, services):
    """Event 1 at Dragon Cards and 2 at Hobby Port upcoming, 3 cancelled, 4 already over; players ran and ana."""
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(
        store_event(1),
        store_event(2, store_id=30, store_name="Hobby Port"),
        store_event(3, store_name="Gone Cards", cancelled=True),
        store_event(4, starts_at=dt.datetime(2026, 10, 3, 17, tzinfo=MADRID)),
    )
    wired.stores.update()
    for name in ("ran", "ana"):
        services.players.set_field(services.players.add().id, "username", name)
    return wired


def _ids(services) -> dict[str, int]:
    return {p.username: p.id for p in services.players.all()}


def _sign_in(wired, services, name: str) -> None:
    token = {"ran": "token-1", "ana": "token-2"}[name]
    account = wired.tcg_plus.accounts[token]
    player_id = _ids(services)[name]
    wired.vault.set(tcg_plus_token(player_id), token)
    wired.vault.set(tcg_plus_account(player_id), json.dumps({"name": account.player_name, "id": account.account_id}))
    wired.entries._accounts = None  # re-read, as after a restart


@pytest.fixture
def both(listed, services):
    _sign_in(listed, services, "ran")
    _sign_in(listed, services, "ana")
    return listed


def _stores(fake_page, services) -> StoresView:
    view = StoresView(fake_page, services)
    view.refresh()
    return view


def _buttons(control, label):
    return [c for c in walk(control) if isinstance(c, ft.FilledButton | ft.TextButton) and c.content == label]


def _chips(control, name):
    return [c for c in walk(control) if isinstance(c, ft.Chip) and getattr(c.label, "value", c.label) == name]


def _message(fake_page) -> str:
    return fake_page.show_dialog.call_args.args[0].content.value


# ---------------------------------------------------------------- store cards


def test_nobody_signed_in_register_says_where_to_sign_in(fake_page, services, listed):
    view = _stores(fake_page, services)
    view._past.value = True
    view._past.on_change(None)
    registers = _buttons(view.control, "Register")
    assert len(registers) == 2  # not the cancelled one, not the past one
    registers[0].on_click(None)
    assert "Players tab" in _message(fake_page) and listed.tcg_plus.calls == []


def test_one_chip_per_signed_in_player(fake_page, services, listed):
    _sign_in(listed, services, "ana")
    view = _stores(fake_page, services)
    assert len(_chips(view.control, "ana")) == 2 and not _chips(view.control, "ran")
    assert not _buttons(view.control, "Register")
    assert _chips(view.control, "ana")[0].tooltip == "Register ana on Bandai TCG+"


def test_register_and_cancel_one_player(fake_page, services, both):
    view = _stores(fake_page, services)
    _chips(view.control, "ana")[0].on_select(None)
    assert both.tcg_plus.calls == [("register", "Ana", 1)]
    assert _message(fake_page).startswith("ana is registered at Dragon Cards, Sat 10 Oct")
    ana = _chips(view.control, "ana")[0]
    assert ana.selected and ana.tooltip == "ana is registered. Click to cancel their entry"
    assert not _chips(view.control, "ran")[0].selected

    ana.on_select(None)  # asks first
    assert "Cancel ana's entry?" in texts(view.control) and both.tcg_plus.calls == [("register", "Ana", 1)]
    _buttons(view.control, "Keep entry")[0].on_click(None)
    assert _chips(view.control, "ana")[0].selected

    _chips(view.control, "ana")[0].on_select(None)
    _buttons(view.control, "Cancel entry")[0].on_click(None)
    assert both.tcg_plus.calls[-1] == ("cancel", "Ana", 1)
    assert _message(fake_page).startswith("ana's entry at Dragon Cards")
    assert not _chips(view.control, "ana")[0].selected


def test_entries_read_from_tcg_plus_show_per_player(fake_page, services, both):
    both.tcg_plus.entries = {"bnid-1": {2}}
    both.entries.refresh()
    view = _stores(fake_page, services)
    ran = {c.selected for c in _chips(view.control, "ran")}
    ana = {c.selected for c in _chips(view.control, "ana")}
    assert ran == {True, False} and ana == {False}


def test_a_step_only_tcg_plus_can_do_opens_the_event_there(fake_page, services, both):
    both.tcg_plus.conditions_for = {1: EntryConditions(questionnaire=True)}
    view = _stores(fake_page, services)
    fake_page.run_task.reset_mock()
    _chips(view.control, "ran")[0].on_select(None)
    assert "Opening it on TCG+" in _message(fake_page)
    fake_page.run_task.assert_called()  # the browser opens on the page loop
    assert both.tcg_plus.calls == []


@pytest.mark.parametrize(
    ("answer", "expected"),
    [
        (EntryResult(EntryOutcome.WAITLISTED), "ran is on the waiting list"),
        (EntryResult(EntryOutcome.REFUSED, "penalty user"), "TCG+ refused ran: penalty user"),
    ],
)
def test_each_answer_is_reported(fake_page, services, both, answer, expected):
    both.tcg_plus.answer = answer
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    assert expected in _message(fake_page)


def test_tcg_plus_down_is_shown(fake_page, services, both):
    both.tcg_plus.down = SourceError("offline")
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    assert _message(fake_page) == "Could not reach TCG+: offline"
    assert _chips(view.control, "ran")[0].disabled is False  # usable again


def test_an_expired_session_drops_that_players_chip(fake_page, services, both):
    both.tcg_plus.valid = {"token-2"}
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    assert "TCG+ signed ran out" in _message(fake_page)
    assert not _chips(view.control, "ran") and _chips(view.control, "ana")


def test_the_map_panel_registers_too(fake_page, services, both):
    services.settings.update(lambda s: setattr(s.view.map, "stores", True))
    view = MapView(fake_page, services)
    view.refresh()
    view._select_store(7)
    _chips(view._panel, "ran")[0].on_select(None)
    assert both.tcg_plus.calls == [("register", "Ran", 1)]
    assert _chips(view._panel, "ran")[0].selected


# ---------------------------------------------------------------- players tab


def _players(fake_page, services) -> PlayersView:
    view = PlayersView(fake_page, services)
    view.refresh()
    return view


def _card_of(view, name):
    return next(
        card for card in view._list.controls if any(isinstance(c, ft.Text) and c.value == name for c in walk(card))
    )


def _token_field(card) -> ft.TextField:
    field = next(c for c in walk(card) if isinstance(c, ft.TextField) and c.label == "Session token")
    field.update = lambda: None  # not on a real page
    return field


def _open_token(card) -> None:
    """Click the "Use a token" link that reveals the token field."""
    _buttons(card, "Use a token")[0].on_click(None)


def _sign_in_button(card) -> ft.FilledTonalButton:
    return next(c for c in walk(card) if isinstance(c, ft.FilledTonalButton) and c.content == "Sign in")


def _click_sign_in(fake_page, card) -> None:
    """Click Sign in; what the worker hands to the page then runs at once."""
    fake_page.run_task.side_effect = lambda task: asyncio.run(task())
    _sign_in_button(card).on_click(None)


def _finish_window() -> None:
    for thread in threading.enumerate():
        if thread.name == "bounty-board-sign-in-window":
            thread.join(timeout=5)


def test_each_player_card_has_its_own_tcg_plus_row(fake_page, services, listed):
    _sign_in(listed, services, "ana")
    view = _players(fake_page, services)
    ran, ana = _card_of(view, "ran"), _card_of(view, "ana")
    assert "Not signed in" in texts(ran)
    assert _sign_in_button(ran) and _buttons(ran, "Use a token")
    assert "Signed in as Ana" in texts(ana) and _buttons(ana, "Sign out")


def test_pasted_token(fake_page, services, listed):
    view = _players(fake_page, services)
    _open_token(_card_of(view, "ana"))
    field = _token_field(_card_of(view, "ana"))
    field.value = "nonsense"
    field.on_blur(None)
    assert field.error == "TCG+ didn't accept this token."
    field.value = "token-2"
    field.on_blur(None)
    assert field.error is None and "Signed in as Ana" in texts(_card_of(view, "ana"))
    assert not [c for c in walk(_card_of(view, "ana")) if isinstance(c, ft.TextField) and c.label == "Session token"]


def test_pasted_token_of_another_player(fake_page, services, listed):
    _sign_in(listed, services, "ran")
    view = _players(fake_page, services)
    _open_token(_card_of(view, "ana"))
    field = _token_field(_card_of(view, "ana"))
    field.value = "token-1"
    field.on_blur(None)
    assert field.error.startswith("That TCG+ account is already ran's")


def test_sign_in_window(fake_page, services, listed):
    listed.sign_in_window.token = "token-2"
    listed.sign_in_window.hold = threading.Event()
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ana"))
    ana, ran = _card_of(view, "ana"), _card_of(view, "ran")
    assert "Sign in in the TCG+ window…" in texts(ana) and _buttons(ana, "Cancel")
    assert _sign_in_button(ran).disabled  # one window at a time
    listed.sign_in_window.hold.set()
    _finish_window()
    assert "Signed in as Ana" in texts(_card_of(view, "ana")) and _message(fake_page) == "ana: Signed in as Ana."
    assert not _sign_in_button(_card_of(view, "ran")).disabled


def test_sign_in_window_opens_over_the_app(fake_page, services, listed):
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ran"))
    _finish_window()
    assert listed.sign_in_window.opened == [Area(100, 50, 1200, 900)]


def test_sign_in_window_closed_first(fake_page, services, listed):
    listed.sign_in_window.token = None
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ran"))
    _finish_window()
    assert "Not signed in" in texts(_card_of(view, "ran")) and not fake_page.show_dialog.called
    assert not _sign_in_button(_card_of(view, "ana")).disabled


def test_sign_in_window_that_cannot_open(fake_page, services, listed):
    listed.sign_in_window.error = SignInWindowError("no WebView2")
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ran"))
    _finish_window()
    assert _message(fake_page) == "Couldn't show the sign-in window (no WebView2). Use a token instead."


def test_sign_in_window_with_another_players_account(fake_page, services, listed):
    _sign_in(listed, services, "ran")
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ana"))  # signs in as Ran's token-1
    _finish_window()
    assert _message(fake_page).startswith("That TCG+ account is already ran's")
    assert "Not signed in" in texts(_card_of(view, "ana"))


def test_cancel_closes_the_sign_in_window(fake_page, services, listed):
    view = _players(fake_page, services)
    view._accounts._waiting = _ids(services)["ran"]
    view.refresh()
    _buttons(_card_of(view, "ran"), "Cancel")[0].on_click(None)
    assert listed.sign_in_window.closed == 1


def test_sign_out_one_player(fake_page, services, both):
    view = _players(fake_page, services)
    _buttons(_card_of(view, "ran"), "Sign out")[0].on_click(None)
    assert "Not signed in" in texts(_card_of(view, "ran")) and "Signed in as Ana" in texts(_card_of(view, "ana"))
    assert set(services.entries.accounts()) == {_ids(services)["ana"]}


def test_deleting_a_player_signs_them_out(fake_page, services, both):
    ran = _ids(services)["ran"]
    view = _players(fake_page, services)
    view._ask(ran)
    view._delete(ran)
    assert both.vault.get(tcg_plus_token(ran)) == "" and ran not in services.entries.accounts()
