#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:34.003795
Revised: 2026/10/27 16:16:21.109726

Entering store events per player from the Stores tab and the Map panel, and
each player's TCG+ account controls in their Players tab card header, on real data with a fake
TCG+ underneath.
"""

import asyncio
import datetime as dt
import json
import logging
import threading

import flet as ft
import pytest

from bounty_board.application.ports.settings import SecretVaultError, tcg_plus_account, tcg_plus_token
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
    """The player's chips, whatever state they are in."""
    labels = {name, f"{name} registered", f"{name}…"}
    return [c for c in walk(control) if isinstance(c, ft.Chip) and getattr(c.label, "value", c.label) in labels]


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


def test_a_click_before_the_entries_are_read_finds_the_player_already_in(fake_page, services, both):
    both.tcg_plus.entries = {"bnid-2": {1}}  # entered on the TCG+ site; not read yet since the app started
    view = _stores(fake_page, services)
    assert not _chips(view.control, "ana")[0].selected
    _chips(view.control, "ana")[0].on_select(None)
    assert both.tcg_plus.calls == []
    assert _message(fake_page).startswith("ana is already registered at Dragon Cards")
    assert _chips(view.control, "ana")[0].selected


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


def _cancel_left_to_the_site(fake_page, services, both) -> StoresView:
    """Ana registered at event 1, then Cancel entry clicked; TCG+ won't take it from the app. Tasks the worker
    hands to the page run at once, a browser launch only recorded."""
    view = _stores(fake_page, services)
    _chips(view.control, "ana")[0].on_select(None)
    both.tcg_plus.cancel_answer = EntryResult(EntryOutcome.CANCEL_ON_SITE)
    _chips(view.control, "ana")[0].on_select(None)
    launches: list[str] = []
    fake_page.launch_url = lambda url: asyncio.sleep(0, launches.append(url))
    fake_page.run_task.side_effect = _run_now
    fake_page.launches = launches
    _buttons(view.control, "Cancel entry")[0].on_click(None)
    return view


def _run_now(task) -> None:
    """Run a page task to its end, in a thread of its own: a task may hand the page another one."""
    worker = threading.Thread(target=asyncio.run, args=(task(),))
    worker.start()
    worker.join(5)


def _finish_cancel_window() -> None:
    for thread in threading.enumerate():
        if thread.name == "bounty-board-cancel-window":
            thread.join(timeout=5)


def test_a_cancellation_tcg_plus_wont_take_is_done_on_its_page_in_the_app(fake_page, services, both):
    both.sign_in_window.hold = threading.Event()
    both.sign_in_window.on_visit = lambda: both.tcg_plus.entries["bnid-2"].discard(1)
    view = _cancel_left_to_the_site(fake_page, services, both)
    assert "Cancel it on the TCG+ page that opens" in _message(fake_page)
    assert _chips(view.control, "ana")[0].disabled  # waits for the window
    both.sign_in_window.hold.set()
    _finish_cancel_window()
    assert both.sign_in_window.visits == [("token-2", "https://www.bandai-tcg-plus.com/event/1")]
    assert both.sign_in_window.opened == [Area(100, 50, 1200, 900)]
    assert _message(fake_page).startswith("ana's entry at Dragon Cards")
    ana = _chips(view.control, "ana")[0]
    assert not ana.selected and not ana.disabled and fake_page.launches == []


def test_closing_the_tcg_plus_page_without_cancelling_says_so(fake_page, services, both):
    view = _cancel_left_to_the_site(fake_page, services, both)
    _finish_cancel_window()
    assert _message(fake_page).startswith("ana is still entered at Dragon Cards")
    assert _chips(view.control, "ana")[0].selected and not _chips(view.control, "ana")[0].disabled


def test_a_tcg_plus_window_that_cannot_open_falls_back_to_the_browser(fake_page, services, both):
    both.sign_in_window.error = SignInWindowError("no WebView2")
    view = _cancel_left_to_the_site(fake_page, services, both)
    _finish_cancel_window()
    assert "Couldn't show the TCG+ window (no WebView2)" in _message(fake_page)
    assert fake_page.launches == ["https://www.bandai-tcg-plus.com/event/1"]
    assert _chips(view.control, "ana")[0].selected and not _chips(view.control, "ana")[0].disabled


def test_tcg_plus_down_after_the_page_is_shown(fake_page, services, both):
    both.sign_in_window.on_visit = lambda: setattr(both.tcg_plus, "down", SourceError("offline"))
    view = _cancel_left_to_the_site(fake_page, services, both)
    _finish_cancel_window()
    assert _message(fake_page) == "Could not reach TCG+: offline"
    assert not _chips(view.control, "ana")[0].disabled


def test_a_session_gone_after_the_page_drops_the_chip(fake_page, services, both):
    both.sign_in_window.on_visit = lambda: setattr(both.tcg_plus, "valid", {"token-1"})
    view = _cancel_left_to_the_site(fake_page, services, both)
    _finish_cancel_window()
    assert "TCG+ signed ana out" in _message(fake_page)
    assert not _chips(view.control, "ana") and _chips(view.control, "ran")


def test_a_bug_while_cancelling_on_the_page_frees_the_chip(fake_page, services, both, caplog):
    both.sign_in_window.on_visit = lambda: 1 / 0
    view = _cancel_left_to_the_site(fake_page, services, both)
    _finish_cancel_window()
    assert "ZeroDivisionError" in _message(fake_page) and "failed" in caplog.text
    assert not _chips(view.control, "ana")[0].disabled


def test_the_cancel_outcome_is_dropped_when_the_app_closed_meanwhile(fake_page, services, both, caplog):
    both.sign_in_window.hold = threading.Event()
    _cancel_left_to_the_site(fake_page, services, both)
    fake_page.run_task.side_effect = RuntimeError("event loop is closed")
    with caplog.at_level(logging.INFO, logger="bounty_board.ui.views.store_entry"):
        both.sign_in_window.hold.set()
        _finish_cancel_window()
    assert "not shown: window already closed" in caplog.text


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


def test_entry_row_is_labelled(fake_page, services, both):
    view = _stores(fake_page, services)
    row = next(
        c for c in walk(view.control) if isinstance(c, ft.Row) and any(isinstance(x, ft.Chip) for x in c.controls)
    )
    label = row.controls[0]
    assert isinstance(label, ft.Text) and label.value == "Register on TCG+:"
    assert label.tooltip == "Register on TCG+: click a player to enter them, click again to cancel"


def test_registered_chip_reads_registered(fake_page, services, both):
    from bounty_board.ui import themes

    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    ran, ana = _chips(view.control, "ran")[0], _chips(view.control, "ana")[0]
    assert ran.label.value == "ran registered" and ran.leading.icon == ft.Icons.CHECK_CIRCLE
    assert ran.bgcolor == themes.active().tint("new") and ran.label.color == themes.active().ink("new")
    assert ana.label.value == "ana" and ana.leading.icon == ft.Icons.PERSON_ADD_ALT_1
    assert ana.border_side.color == ft.Colors.PRIMARY


def test_working_chip_shows_progress(fake_page, services, both):
    view = _stores(fake_page, services)
    view._entry._busy.add((1, _ids(services)["ran"]))
    view.refresh()
    chip = _chips(view.control, "ran")[0]
    assert chip.disabled and isinstance(chip.leading, ft.ProgressRing) and chip.label.value == "ran…"


def test_unknown_entry_looks_unregistered(fake_page, services, both, monkeypatch):
    monkeypatch.setattr(services.entries, "entered", lambda player_id, event_id: None)
    view = _stores(fake_page, services)
    chip = _chips(view.control, "ran")[0]
    assert chip.label.value == "ran" and chip.leading.icon == ft.Icons.PERSON_ADD_ALT_1 and not chip.selected


# ---------------------------------------------------------- registered filter


def _filtered(fake_page, services, value):
    view = _stores(fake_page, services)
    view._registered.value = value
    view._registered.on_select(None)
    return view


def _shown(view) -> list[int]:
    return [v.event.id for v in view.visible()]


@pytest.fixture
def entered(both):
    """ran is entered in event 1, ana in event 2."""
    both.tcg_plus.entries = {"bnid-1": {1}, "bnid-2": {2}}
    both.entries.refresh()
    return both


def test_registered_filter_lists_signed_in_players_only(fake_page, services, listed):
    _sign_in(listed, services, "ana")
    view = _stores(fake_page, services)
    assert [o.text for o in view._registered.options] == ["All events", "Anyone registered", "ana"]
    assert view._registered.tooltip == "Only events these players are registered for on TCG+"


def test_registered_filter_is_greyed_out_with_nobody_signed_in(fake_page, services, listed):
    view = _stores(fake_page, services)
    assert view._registered.disabled and view._registered.value == ""
    assert view._registered.tooltip == "Sign a player in to TCG+ on the Players tab to filter by entries"


def test_registered_filter_keeps_one_players_events(fake_page, services, entered):
    assert _shown(_filtered(fake_page, services, str(_ids(services)["ran"]))) == [1]


def test_registered_filter_anyone(fake_page, services, entered):
    view = _filtered(fake_page, services, "*")
    assert _shown(view) == [1, 2] and 3 not in _shown(view)


def test_registered_filter_counts_unknown_as_not_registered(fake_page, services, both, monkeypatch):
    monkeypatch.setattr(services.entries, "entered", lambda player_id, event_id: None)
    assert _shown(_filtered(fake_page, services, "*")) == []


def test_registered_filter_combines_with_search_and_types(fake_page, services, entered):
    view = _filtered(fake_page, services, "*")
    assert sum(view._types._counts.values()) == 2  # the type menu counts what the filter leaves
    view._search.value = "hobby"
    view._render()
    assert _shown(view) == [2]
    view._registered.value = str(_ids(services)["ran"])
    view._registered.on_select(None)
    assert _shown(view) == [] and sum(view._types._counts.values()) == 0


def test_cancelling_while_filtered_removes_the_card(fake_page, services, entered):
    view = _filtered(fake_page, services, str(_ids(services)["ran"]))
    _chips(view.control, "ran")[0].on_select(None)
    _buttons(view.control, "Cancel entry")[0].on_click(None)
    assert _shown(view) == [] and not _chips(view.control, "ran")


def test_registered_filter_is_remembered_and_falls_back_when_signed_out(fake_page, services, entered):
    ran = _ids(services)["ran"]
    _filtered(fake_page, services, str(ran))
    assert services.settings.current.view.stores.registered == str(ran)
    assert _stores(fake_page, services)._registered.value == str(ran)  # a restart keeps it
    services.entries.sign_out(ran)
    view = _stores(fake_page, services)
    assert view._registered.value == "" and services.settings.current.view.stores.registered == ""


def test_registered_filter_empty_state_text(fake_page, services, both):
    view = _filtered(fake_page, services, "*")
    assert "No events with these players registered." in texts(view.control)
    view._search.value = "nowhere at all"
    view._render()
    assert "No events with these players registered." not in texts(view.control)


def test_store_page_ignores_the_registered_filter(fake_page, services, entered):
    view = _filtered(fake_page, services, str(_ids(services)["ana"]))
    assert [v.event.id for v in view.store_events(7)] != []
    view.open_store(7)
    assert "Dragon Cards" in texts(view.control)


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
    return next(c for c in walk(card) if isinstance(c, ft.FilledTonalButton) and c.content == "Sign in to TCG+")


def _signed_out(card) -> bool:
    """The card offers Sign in, so it is signed out."""
    return any(isinstance(c, ft.FilledTonalButton) and c.content == "Sign in to TCG+" for c in walk(card))


def _pill(name: str) -> str:
    return f"TCG+ · Signed in as {name}"


def _header(card):
    return card.content.controls[0]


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
    assert _signed_out(ran) and _buttons(ran, "Use a token")
    assert _pill("Ana") in texts(ana) and _buttons(ana, "Sign out")


def test_pasted_token(fake_page, services, listed):
    view = _players(fake_page, services)
    _open_token(_card_of(view, "ana"))
    field = _token_field(_card_of(view, "ana"))
    field.value = "nonsense"
    field.on_blur(None)
    assert field.error == "TCG+ didn't accept this token."
    field.value = "token-2"
    field.on_blur(None)
    assert field.error is None and _pill("Ana") in texts(_card_of(view, "ana"))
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
    assert "TCG+ · Sign in in the TCG+ window…" in texts(ana) and _buttons(ana, "Cancel")
    assert _sign_in_button(ran).disabled  # one window at a time
    listed.sign_in_window.hold.set()
    _finish_window()
    assert _pill("Ana") in texts(_card_of(view, "ana")) and _message(fake_page) == "ana: Signed in as Ana."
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
    assert _signed_out(_card_of(view, "ran")) and not fake_page.show_dialog.called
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
    assert _signed_out(_card_of(view, "ana"))


def test_cancel_closes_the_sign_in_window(fake_page, services, listed):
    view = _players(fake_page, services)
    view._accounts._waiting = _ids(services)["ran"]
    view.refresh()
    _buttons(_card_of(view, "ran"), "Cancel")[0].on_click(None)
    assert listed.sign_in_window.closed == 1


def test_sign_out_one_player(fake_page, services, both):
    view = _players(fake_page, services)
    _buttons(_card_of(view, "ran"), "Sign out")[0].on_click(None)
    assert _signed_out(_card_of(view, "ran")) and _pill("Ana") in texts(_card_of(view, "ana"))
    assert set(services.entries.accounts()) == {_ids(services)["ana"]}


def test_deleting_a_player_signs_them_out(fake_page, services, both):
    ran = _ids(services)["ran"]
    view = _players(fake_page, services)
    view._ask(ran)
    view._delete(ran)
    assert both.vault.get(tcg_plus_token(ran)) == "" and ran not in services.entries.accounts()


def test_delete_keeps_the_player_when_the_vault_fails(fake_page, services, both, monkeypatch):
    ran = _ids(services)["ran"]
    view = _players(fake_page, services)

    def broken(player_id):
        raise SecretVaultError("locked")

    monkeypatch.setattr(services.entries, "sign_out", broken)
    view._ask(ran)
    view._delete(ran)
    assert "locked" in _message(fake_page) and ran in _ids(services).values()


def test_account_state_sits_in_the_card_header(fake_page, services, listed):
    _sign_in(listed, services, "ana")
    view = _players(fake_page, services)
    view._accounts._waiting = None
    assert _pill("Ana") in texts(_header(_card_of(view, "ana")))  # signed in
    assert _signed_out(_header(_card_of(view, "ran")))  # signed out
    view._accounts._waiting = _ids(services)["ran"]
    view.refresh()
    assert "TCG+ · Sign in in the TCG+ window…" in texts(_header(_card_of(view, "ran")))  # waiting
    assert _buttons(_header(_card_of(view, "ran")), "Cancel")


def test_token_field_opens_under_the_header(fake_page, services, listed):
    view = _players(fake_page, services)
    _open_token(_card_of(view, "ana"))
    token = _card_of(view, "ana").content.controls[1].controls[0]
    assert isinstance(token, ft.TextField) and token.label == "Session token" and token.expand
    assert not any(isinstance(c, ft.TextField) for c in walk(_header(_card_of(view, "ana"))))
    field = _token_field(_card_of(view, "ana"))
    field.value = "token-2"
    field.on_blur(None)
    assert isinstance(_card_of(view, "ana").content.controls[1], ft.ResponsiveRow)  # straight to the fields


def test_sign_in_is_disabled_while_a_window_is_open(fake_page, services, listed):
    view = _players(fake_page, services)
    view._accounts._waiting = _ids(services)["ran"]
    view.refresh()
    assert _sign_in_button(_card_of(view, "ana")).disabled


@pytest.mark.regression
def test_an_unexpected_sign_in_error_is_logged_and_sign_in_works_again(fake_page, services, listed, caplog):
    """Only the expected errors were caught: any other ended the worker with every player's Sign in greyed out
    until the app was restarted."""
    listed.sign_in_window.error = KeyError("token")
    view = _players(fake_page, services)
    with caplog.at_level("ERROR", "bounty_board.ui.views.player_account"):
        _click_sign_in(fake_page, _card_of(view, "ran"))
        _finish_window()
    assert _message(fake_page) == "Sign-in failed: KeyError: 'token'"
    assert not _sign_in_button(_card_of(view, "ana")).disabled and not _sign_in_button(_card_of(view, "ran")).disabled
    assert any(r.exc_info for r in caplog.records)


def test_sign_in_window_token_refused(fake_page, services, listed):
    listed.sign_in_window.token = "nonsense"
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ran"))
    _finish_window()
    assert _message(fake_page) == "TCG+ didn't accept this token."


def test_sign_in_window_with_tcg_plus_down(fake_page, services, listed, monkeypatch):
    def down(player_id, over):
        raise SourceError("TCG+ down")

    monkeypatch.setattr(services.entries, "sign_in_with_window", down)
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ran"))
    _finish_window()
    assert _message(fake_page) == "Sign-in failed: TCG+ down"


def test_sign_in_window_finished_after_the_app_closed_is_logged(fake_page, services, listed, caplog):
    view = _players(fake_page, services)
    fake_page.run_task.side_effect = RuntimeError("destroyed session")
    with caplog.at_level("INFO", "bounty_board.ui.views.player_account"):
        _sign_in_button(_card_of(view, "ran")).on_click(None)
        _finish_window()
    assert "window already closed" in caplog.text


def test_a_second_sign_in_while_one_window_is_open_does_nothing(fake_page, services, listed):
    view = _players(fake_page, services)
    ran = next(p for p in services.players.all() if p.handle == "ran")
    view._accounts._waiting = _ids(services)["ana"]
    view._accounts._open_window(ran)
    assert listed.sign_in_window.opened == [] and view._accounts._waiting == _ids(services)["ana"]


def test_sign_in_window_without_the_app_position(fake_page, services, listed):
    fake_page.window.left = None
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ran"))
    _finish_window()
    assert listed.sign_in_window.opened == [None]


def test_an_empty_token_does_nothing(fake_page, services, listed, monkeypatch):
    calls = []
    monkeypatch.setattr(services.entries, "sign_in_with_token", lambda *a: calls.append(a))
    view = _players(fake_page, services)
    _open_token(_card_of(view, "ana"))
    field = _token_field(_card_of(view, "ana"))
    field.value = "   "
    field.on_blur(None)
    assert calls == [] and field.error is None


def test_a_token_with_tcg_plus_down(fake_page, services, listed, monkeypatch):
    def down(player_id, token):
        raise SourceError("TCG+ down")

    monkeypatch.setattr(services.entries, "sign_in_with_token", down)
    view = _players(fake_page, services)
    _open_token(_card_of(view, "ana"))
    field = _token_field(_card_of(view, "ana"))
    field.value = "token-2"
    field.on_blur(None)
    assert field.error == "Sign-in failed: TCG+ down"


def test_closing_the_token_field(fake_page, services, listed):
    view = _players(fake_page, services)
    _open_token(_card_of(view, "ana"))
    _open_token(_card_of(view, "ana"))
    assert not [c for c in walk(_card_of(view, "ana")) if isinstance(c, ft.TextField) and c.label == "Session token"]


def test_sign_out_with_the_vault_locked_says_so(fake_page, services, both, monkeypatch):
    def broken(player_id):
        raise SecretVaultError("locked")

    monkeypatch.setattr(services.entries, "sign_out", broken)
    view = _players(fake_page, services)
    _buttons(_card_of(view, "ran"), "Sign out")[0].on_click(None)
    assert _message(fake_page) == "Could not save: locked"
