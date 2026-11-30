#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:34.003795
Revised: 2026/11/15 00:18:58.087475

Entering store events per player from the Stores tab and the Map panel, and
each player's TCG+ account controls in their Players tab card header, on real data with a fake
TCG+ underneath.
"""

import asyncio
import datetime as dt
import json
import logging
import threading
from types import SimpleNamespace

import flet as ft
import pytest

from bounty_board.application.ports.settings import SecretVaultError, tcg_plus_account, tcg_plus_token
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store_entries import Area, SignInWindowError
from bounty_board.domain.preferences import to_dict
from bounty_board.domain.store_entries import (
    Answer,
    EntryConditions,
    EntryOutcome,
    EntryResult,
    Question,
    QuestionKind,
    Questionnaire,
    TcgPlusAccount,
)
from bounty_board.ui import themes
from bounty_board.ui.views import store_entry
from bounty_board.ui.views.map import MapView
from bounty_board.ui.views.player_account import _signed_in_text, sign_in_window_look
from bounty_board.ui.views.players import PlayersView
from bounty_board.ui.views.stores import StoresView
from tests.fakes import HOME, MADRID, store_event
from tests.ui.conftest import run_now, texts, walk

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


@pytest.fixture(autouse=True)
def page_loop(fake_page):
    """Tasks handed to the page run at once; a browser launch is only recorded."""
    launches: list[str] = []
    fake_page.launch_url = lambda url: asyncio.sleep(0, launches.append(url))
    fake_page.run_task.side_effect = _run_now
    fake_page.launches = launches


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


def test_a_questionnaire_the_app_cant_show_opens_the_event_on_tcg_plus(fake_page, services, both):
    both.tcg_plus.conditions_for = {1: EntryConditions(questionnaire=Questionnaire((PLAYED,), unsupported=True))}
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    assert "a questionnaire the app can't show" in _message(fake_page)
    assert fake_page.launches == ["https://www.bandai-tcg-plus.com/event/1"]
    assert both.tcg_plus.calls == [] and _chips(view.control, "ran")


# ---------------------------------------------------------------- questionnaires

PLAYED = Question(11, QuestionKind.SINGLE, "Played before?", True, ("Yes", "No"))
COMMENT = Question(12, QuestionKind.TEXT, "Anything to add?")
AGE = Question(13, QuestionKind.NUMBER, "Age")
DECKS = Question(14, QuestionKind.MULTIPLE, "Decks", True, ("Red", "Blue", "Green"))
ASKS = Questionnaire((PLAYED, COMMENT, AGE, DECKS), "Thanks for applying.")


@pytest.fixture
def asking(both, monkeypatch):
    """Event 1 asks ``ASKS`` before entering; controls update in place without a real page."""
    both.tcg_plus.conditions_for = {1: EntryConditions(questionnaire=ASKS)}
    for kind in (ft.FilledButton, ft.TextField, ft.Checkbox, ft.RadioGroup):
        monkeypatch.setattr(kind, "update", lambda self: None)
    return both


def _open_questionnaire(fake_page, services) -> StoresView:
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    return view


def _of(control, kind):
    """Controls of a kind in the open questionnaire (none when no questionnaire is open)."""
    forms = [
        c
        for c in walk(control)
        if isinstance(c, ft.Column) and c.controls and texts(c.controls[0])[:1] == ["TCG+ asks before entering ran:"]
    ]
    return [c for form in forms for c in walk(form) if isinstance(c, kind)]


def _step(view) -> str:
    """The open questionnaire's "Question n of N" line; empty when it has none."""
    return next((s for s in texts(view.control) if s.startswith("Question ")), "")


def _next(view) -> None:
    _buttons(view.control, "Next")[0].on_click(None)


def _previous(view) -> None:
    _buttons(view.control, "Previous")[0].on_click(None)


def _pick(view, value: str) -> None:
    group = _of(view.control, ft.RadioGroup)[0]
    group.value = value
    group.on_change(SimpleNamespace(control=group))


def _type(view, value: str):
    """Types ``value`` into the text or number field shown; returns the field."""
    field = _of(view.control, ft.TextField)[0]
    field.value = value
    field.on_change(SimpleNamespace(control=field))
    return field


def _tick(view, *labels: str) -> None:
    boxes = {b.label: b for b in _of(view.control, ft.Checkbox)}
    for label in labels:
        boxes[label].value = True
        boxes[label].on_change(SimpleNamespace(control=boxes[label]))


def _answer_required(view) -> None:
    """Answers "Played before?" with No (which moves on), goes Next past "Anything to add?" and "Age", and
    ticks Blue then Red on "Decks"."""
    _pick(view, "No")
    _next(view)
    _next(view)
    _tick(view, "Blue", "Red")


def _register(view):
    return _buttons(view.control, "Register")[0]


def test_a_questionnaire_opens_on_its_first_question(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    shown = texts(view.control)
    assert "TCG+ asks before entering ran:" in shown and "Thanks for applying." in shown
    assert _step(view) == "Question 1 of 4" and "Played before? *" in shown
    assert [r.value for r in walk(_of(view.control, ft.RadioGroup)[0]) if isinstance(r, ft.Radio)] == ["Yes", "No"]
    assert "Anything to add?" not in shown and "Decks *" not in shown
    assert not _of(view.control, ft.TextField) and not _of(view.control, ft.Checkbox)
    assert _buttons(view.control, "Previous")[0].disabled and not _buttons(view.control, "Next")[0].disabled
    assert len(_chips(view.control, "ran")) == 1  # only the other event's chip row
    assert asking.tcg_plus.calls == [] and not fake_page.show_dialog.called  # no dialog


def test_picking_a_choice_moves_to_the_next_question(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    _pick(view, "No")
    assert _step(view) == "Question 2 of 4" and "Anything to add?" in texts(view.control)
    comment = _of(view.control, ft.TextField)[0]
    assert comment.autofocus and comment.multiline  # type at once; Enter makes a new line, so it doesn't move on
    assert not _buttons(view.control, "Previous")[0].disabled


def test_next_and_previous_keep_the_answers(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    _pick(view, "No")
    _type(view, "Bring sleeves")
    _next(view)
    _next(view)
    _tick(view, "Blue")
    for _ in range(3):
        _previous(view)
    assert _step(view) == "Question 1 of 4" and _of(view.control, ft.RadioGroup)[0].value == "No"
    _next(view)
    assert _of(view.control, ft.TextField)[0].value == "Bring sleeves"
    _next(view)
    _next(view)
    assert {b.label for b in _of(view.control, ft.Checkbox) if b.value} == {"Blue"}


def test_changing_an_earlier_choice_moves_on_from_there(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    _answer_required(view)
    for _ in range(3):
        _previous(view)
    _pick(view, "Yes")
    assert _step(view) == "Question 2 of 4"
    _register(view).on_click(None)
    assert asking.tcg_plus.answers_for[1][0] == Answer(PLAYED, ("Yes",))


def test_enter_in_a_number_field_moves_on_only_with_a_number(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    _pick(view, "No")
    _next(view)
    age = _type(view, "seventeen")
    age.on_submit(SimpleNamespace(control=age))
    assert _step(view) == "Question 3 of 4" and age.error == "Enter a number"
    age = _type(view, "17")
    age.on_submit(SimpleNamespace(control=age))
    assert _step(view) == "Question 4 of 4"
    _previous(view)
    age = _type(view, "")
    age.on_submit(SimpleNamespace(control=age))
    assert _step(view) == "Question 4 of 4"  # an optional question left blank moves on too


def test_a_text_field_does_not_move_on_with_enter(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    _pick(view, "No")
    assert _of(view.control, ft.TextField)[0].on_submit is None


def test_the_last_question_has_no_next(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    _answer_required(view)
    assert _step(view) == "Question 4 of 4" and _buttons(view.control, "Next")[0].disabled
    _tick(view, "Green")
    assert _step(view) == "Question 4 of 4"


def test_a_cleared_choice_stays_on_its_question(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    _pick(view, None)
    assert _step(view) == "Question 1 of 4" and _register(view).disabled  # nothing picked: not answered, no move


def test_the_last_choice_question_stays_put_once_answered(fake_page, services, asking):
    asking.tcg_plus.conditions_for = {1: EntryConditions(questionnaire=Questionnaire((COMMENT, PLAYED)))}
    view = _open_questionnaire(fake_page, services)
    _next(view)
    _pick(view, "Yes")
    assert _step(view) == "Question 2 of 2" and not _register(view).disabled


def test_register_stays_dimmed_until_every_required_question_is_answered(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    register = _register(view)
    assert register.disabled and register.tooltip == "Answer the questions marked * first"
    _pick(view, "Yes")
    assert _register(view).disabled
    _next(view)
    _next(view)
    _tick(view, "Blue", "Red")
    assert not _register(view).disabled and _register(view).tooltip is None


def test_register_works_from_any_step(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    _answer_required(view)
    for _ in range(3):
        _previous(view)
    assert _step(view) == "Question 1 of 4" and not _register(view).disabled
    _register(view).on_click(None)
    assert asking.tcg_plus.answers_for[1] == (Answer(PLAYED, ("No",)), Answer(DECKS, ("Blue", "Red")))


def test_registering_sends_the_answers_and_shows_the_player_in(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    _pick(view, "No")
    _next(view)
    _type(view, "17")
    _next(view)
    _tick(view, "Blue", "Red")
    _register(view).on_click(None)
    assert asking.tcg_plus.answers_for[1] == (
        Answer(PLAYED, ("No",)),
        Answer(AGE, ("17",)),
        Answer(DECKS, ("Blue", "Red")),
    )
    assert _message(fake_page).startswith("ran is registered at Dragon Cards")
    ran = _chips(view.control, "ran")[0]
    assert ran.selected and not _of(view.control, ft.RadioGroup)


def test_a_single_question_has_no_navigation(fake_page, services, asking):
    asking.tcg_plus.conditions_for = {1: EntryConditions(questionnaire=Questionnaire((PLAYED,)))}
    view = _open_questionnaire(fake_page, services)
    assert _step(view) == "" and not _buttons(view.control, "Previous") and not _buttons(view.control, "Next")
    _pick(view, "No")
    assert _of(view.control, ft.RadioGroup)[0].value == "No" and not _register(view).disabled


@pytest.mark.regression
def test_a_step_change_redraws_the_cached_card(fake_page, services, asking):
    """The Stores tab keeps each card by what it shows; a key without the step handed back the card still
    showing the question before."""
    view = _open_questionnaire(fake_page, services)
    v = next(v for v in view.visible() if v.event.id == 1)
    before = view._entry.key(v)
    _next(view)
    assert view._entry.key(v) != before and "Anything to add?" in texts(view.control)


def test_navigation_is_disabled_while_registering(fake_page, services, asking, held_work):
    view = _open_questionnaire(fake_page, services)
    held_work.run()
    _answer_required(view)
    _previous(view)
    _register(view).on_click(None)
    assert all(_buttons(view.control, label)[0].disabled for label in ("Previous", "Next", "Back"))
    assert _of(view.control, ft.Checkbox) == [] and _of(view.control, ft.TextField)[0].disabled
    held_work.run()
    assert _chips(view.control, "ran")[0].selected


@pytest.mark.regression
def test_text_in_an_optional_number_question_keeps_register_dimmed(fake_page, services, asking):
    """Text typed into an optional number question used to pass the form, then was dropped without a word on
    the way to TCG+."""
    view = _open_questionnaire(fake_page, services)
    _answer_required(view)
    _previous(view)
    age = _type(view, "seventeen")
    assert age.error == "Enter a number" and _register(view).disabled
    age = _type(view, "17")
    assert age.error is None and not _register(view).disabled


def test_blank_optional_answers_are_not_sent(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    _pick(view, "No")
    comment = _type(view, "   ")
    assert comment.error is None
    _next(view)
    _next(view)
    _tick(view, "Blue", "Red")
    assert not _register(view).disabled
    _register(view).on_click(None)
    assert [a.question for a in asking.tcg_plus.answers_for[1]] == [PLAYED, DECKS]


def test_back_brings_the_chips_back_and_drops_the_answers(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    _answer_required(view)
    _buttons(view.control, "Back")[0].on_click(None)
    assert len(_chips(view.control, "ran")) == 2 and not _of(view.control, ft.Checkbox)
    _chips(view.control, "ran")[0].on_select(None)
    assert _register(view).disabled and _step(view) == "Question 1 of 4"  # a fresh form
    assert asking.tcg_plus.calls == []


def test_answers_tcg_plus_refuses_stay_on_screen_to_fix(fake_page, services, asking):
    asking.tcg_plus.answer = EntryResult(EntryOutcome.REFUSED, "answer out of range")
    view = _open_questionnaire(fake_page, services)
    _answer_required(view)
    _register(view).on_click(None)
    assert _message(fake_page) == "TCG+ refused ran: answer out of range"
    assert _step(view) == "Question 4 of 4"  # on the step it was sent from
    assert {b.label for b in _of(view.control, ft.Checkbox) if b.value} == {"Blue", "Red"}
    assert not _register(view).disabled
    for _ in range(3):
        _previous(view)
    assert _of(view.control, ft.RadioGroup)[0].value == "No"


def test_a_questionnaire_changed_meanwhile_says_what_is_missing(fake_page, services, asking):
    view = _open_questionnaire(fake_page, services)
    _answer_required(view)
    newer = Question(15, QuestionKind.TEXT, "Leader?", True)
    asking.tcg_plus.conditions_for = {1: EntryConditions(questionnaire=Questionnaire((*ASKS.questions, newer)))}
    _register(view).on_click(None)
    assert _message(fake_page) == "Answer every question marked * to register ran."
    assert asking.tcg_plus.calls == [] and _of(view.control, ft.Checkbox)


def test_the_answers_are_not_kept_for_the_next_run(fake_page, services, asking, settings, window_threads):
    view = _open_questionnaire(fake_page, services)
    _answer_required(view)
    assert "Blue" not in json.dumps(to_dict(settings.current), default=str)
    assert not _of(_stores(fake_page, services).control, ft.Checkbox)  # a new window starts with the chips


def _cancel_left_to_the_site(fake_page, services, both) -> StoresView:
    """Ana registered at event 1, then Cancel entry clicked; TCG+ won't take it from the app."""
    view = _stores(fake_page, services)
    _chips(view.control, "ana")[0].on_select(None)
    both.tcg_plus.cancel_answer = EntryResult(EntryOutcome.CANCEL_ON_SITE)
    _chips(view.control, "ana")[0].on_select(None)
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


def test_a_cancellation_tcg_plus_wont_take_is_done_on_its_page_in_the_app(fake_page, services, both, window_threads):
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


def test_closing_the_tcg_plus_page_without_cancelling_says_so(fake_page, services, both, window_threads):
    view = _cancel_left_to_the_site(fake_page, services, both)
    _finish_cancel_window()
    assert _message(fake_page).startswith("ana is still entered at Dragon Cards")
    assert _chips(view.control, "ana")[0].selected and not _chips(view.control, "ana")[0].disabled


def test_a_tcg_plus_window_that_cannot_open_falls_back_to_the_browser(fake_page, services, both, window_threads):
    both.sign_in_window.error = SignInWindowError("no WebView2")
    view = _cancel_left_to_the_site(fake_page, services, both)
    _finish_cancel_window()
    assert _message(fake_page).startswith("Couldn't show the TCG+ window. Opening the event in your browser")
    assert fake_page.launches == ["https://www.bandai-tcg-plus.com/event/1"]
    assert _chips(view.control, "ana")[0].selected and not _chips(view.control, "ana")[0].disabled


def test_tcg_plus_down_after_the_page_is_shown(fake_page, services, both, window_threads):
    both.sign_in_window.on_visit = lambda: setattr(both.tcg_plus, "down", SourceError("offline"))
    view = _cancel_left_to_the_site(fake_page, services, both)
    _finish_cancel_window()
    assert _message(fake_page) == "Couldn't reach TCG+. Check the internet connection and try again in a while."
    assert not _chips(view.control, "ana")[0].disabled


def test_a_session_gone_after_the_page_drops_the_chip(fake_page, services, both, window_threads):
    both.sign_in_window.on_visit = lambda: setattr(both.tcg_plus, "valid", {"token-1"})
    view = _cancel_left_to_the_site(fake_page, services, both)
    _finish_cancel_window()
    assert "TCG+ signed ana out" in _message(fake_page)
    assert not _chips(view.control, "ana") and _chips(view.control, "ran")


def test_a_bug_while_cancelling_on_the_page_frees_the_chip(fake_page, services, both, caplog, window_threads):
    both.sign_in_window.on_visit = lambda: 1 / 0
    view = _cancel_left_to_the_site(fake_page, services, both)
    _finish_cancel_window()
    assert (
        _message(fake_page) == "Something went wrong inside the app. The details are in the log."
        and "failed" in caplog.text
    )
    assert not _chips(view.control, "ana")[0].disabled


def test_the_cancel_outcome_is_dropped_when_the_app_closed_meanwhile(fake_page, services, both, caplog, window_threads):
    both.sign_in_window.hold = threading.Event()
    _cancel_left_to_the_site(fake_page, services, both)
    fake_page.run_task.side_effect = RuntimeError("event loop is closed")
    with caplog.at_level(logging.INFO, logger="bounty_board.ui.background"):
        both.sign_in_window.hold.set()
        _finish_cancel_window()
    assert "not shown: window already closed" in caplog.text


@pytest.mark.parametrize(
    ("answer", "expected"),
    [
        (EntryResult(EntryOutcome.WAITLISTED), "ran is on the waiting list"),
        (EntryResult(EntryOutcome.REFUSED, "penalty user"), "TCG+ refused ran: penalty user"),
        (EntryResult(EntryOutcome.TIME_CLASH), "ran is already entered in another event starting within 2 hours"),
        (EntryResult(EntryOutcome.NOT_ENTERED), "TCG+ has no entry of ran's at Dragon Cards"),
    ],
)
def test_each_answer_is_reported(fake_page, services, both, answer, expected):
    both.tcg_plus.answer = answer
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    assert expected in _message(fake_page)


def test_a_clash_the_app_places_names_the_other_entry(fake_page, services, both, monkeypatch):
    named = EntryResult(EntryOutcome.TIME_CLASH, "Hobby Port, Sat 10 Oct · 18:30")
    monkeypatch.setattr(services.entries, "enter", lambda player_id, event_id: named)
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    assert _message(fake_page).startswith(
        "ran is already entered at Hobby Port, Sat 10 Oct · 18:30, which starts within 2 hours of Dragon Cards"
    )


@pytest.mark.parametrize(
    ("answer", "error"),
    [(EntryResult(EntryOutcome.NOT_ENTERED), False), (EntryResult(EntryOutcome.TIME_CLASH, "Hobby Port"), True)],
)
def test_no_entry_to_cancel_is_news_and_a_clash_a_problem(fake_page, services, both, monkeypatch, answer, error):
    shown = []
    monkeypatch.setattr(store_entry.tk, "show_message", lambda page, text, error=False: shown.append(error))
    both.tcg_plus.answer = answer
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    assert shown == [error]


def test_the_window_stays_responsive_while_tcg_plus_answers(fake_page, services, both, held_work):
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    assert both.tcg_plus.calls == []  # not asked from the click itself
    ran = _chips(view.control, "ran")[0]
    assert ran.disabled and ran.label.value == "ran…"
    held_work.run()
    assert both.tcg_plus.calls == [("register", "Ran", 1)]
    ran = _chips(view.control, "ran")[0]
    assert ran.selected and not ran.disabled


def test_a_request_runs_on_its_own_thread(fake_page, services, both, real_threads):
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    for thread in threading.enumerate():
        if thread.name == store_entry.REQUEST_THREAD:
            thread.join(timeout=5)
    assert both.tcg_plus.calls == [("register", "Ran", 1)] and _chips(view.control, "ran")[0].selected


def test_a_bug_while_asking_tcg_plus_frees_the_chip(fake_page, services, both, caplog):
    both.tcg_plus.down = ZeroDivisionError("division by zero")
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    assert (
        _message(fake_page) == "Something went wrong inside the app. The details are in the log."
        and "TCG+ request for player" in caplog.text
    )
    assert not _chips(view.control, "ran")[0].disabled


def test_an_answer_is_dropped_when_the_app_closed_meanwhile(
    fake_page, services, both, caplog, held_work, real_delivery
):
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    fake_page.run_task.side_effect = RuntimeError("event loop is closed")
    with caplog.at_level(logging.INFO, logger="bounty_board.ui.background"):
        held_work.run()
    assert "not shown: window already closed" in caplog.text


def test_tcg_plus_down_is_shown(fake_page, services, both):
    both.tcg_plus.down = SourceError("offline")
    view = _stores(fake_page, services)
    _chips(view.control, "ran")[0].on_select(None)
    assert _message(fake_page) == "Couldn't reach TCG+. Check the internet connection and try again in a while."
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


def test_store_page_ignores_the_registered_filter(fake_page, services, entered, window_threads):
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
    fake_page.run_task.side_effect = run_now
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


def test_sign_in_window(fake_page, services, listed, window_threads):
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


def test_sign_in_window_opens_over_the_app(fake_page, services, listed, window_threads):
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ran"))
    _finish_window()
    assert listed.sign_in_window.opened == [Area(100, 50, 1200, 900)]


def test_sign_in_window_closed_first(fake_page, services, listed, window_threads):
    listed.sign_in_window.token = None
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ran"))
    _finish_window()
    assert _signed_out(_card_of(view, "ran")) and not fake_page.show_dialog.called
    assert not _sign_in_button(_card_of(view, "ana")).disabled


def test_sign_in_window_that_cannot_open(fake_page, services, listed, window_threads):
    listed.sign_in_window.error = SignInWindowError("no WebView2")
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ran"))
    _finish_window()
    assert _message(fake_page) == "Couldn't show the sign-in window. Use a token instead."


def test_sign_in_window_with_another_players_account(fake_page, services, listed, window_threads):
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
    assert (
        _message(fake_page) == "Couldn't save it in Windows Credential Manager. The details are in the log."
        and ran in _ids(services).values()
    )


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
def test_an_unexpected_sign_in_error_is_logged_and_sign_in_works_again(
    fake_page, services, listed, caplog, window_threads
):
    """Only the expected errors were caught: any other ended the worker with every player's Sign in greyed out
    until the app was restarted."""
    listed.sign_in_window.error = KeyError("token")
    view = _players(fake_page, services)
    with caplog.at_level("ERROR", "bounty_board.ui.views.player_account"):
        _click_sign_in(fake_page, _card_of(view, "ran"))
        _finish_window()
    assert _message(fake_page) == "Sign-in failed: Something went wrong inside the app. The details are in the log."
    assert not _sign_in_button(_card_of(view, "ana")).disabled and not _sign_in_button(_card_of(view, "ran")).disabled
    assert any(r.exc_info for r in caplog.records)


def test_sign_in_window_token_refused(fake_page, services, listed, window_threads):
    listed.sign_in_window.token = "nonsense"
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ran"))
    _finish_window()
    assert _message(fake_page) == "TCG+ didn't accept this token."


def test_sign_in_window_with_tcg_plus_down(fake_page, services, listed, monkeypatch, window_threads):
    def down(player_id, over):
        raise SourceError("TCG+ down")

    monkeypatch.setattr(services.entries, "sign_in_with_window", down)
    view = _players(fake_page, services)
    _click_sign_in(fake_page, _card_of(view, "ran"))
    _finish_window()
    assert (
        _message(fake_page)
        == "Sign-in failed: Couldn't reach TCG+. Check the internet connection and try again in a while."
    )


def test_sign_in_window_finished_after_the_app_closed_is_logged(fake_page, services, listed, caplog, window_threads):
    view = _players(fake_page, services)
    fake_page.run_task.side_effect = RuntimeError("destroyed session")
    with caplog.at_level("INFO", "bounty_board.ui.background"):
        _sign_in_button(_card_of(view, "ran")).on_click(None)
        _finish_window()
    assert "window already closed" in caplog.text


def test_a_second_sign_in_while_one_window_is_open_does_nothing(fake_page, services, listed):
    view = _players(fake_page, services)
    ran = next(p for p in services.players.all() if p.handle == "ran")
    view._accounts._waiting = _ids(services)["ana"]
    view._accounts._open_window(ran)
    assert listed.sign_in_window.opened == [] and view._accounts._waiting == _ids(services)["ana"]


def test_sign_in_window_without_the_app_position(fake_page, services, listed, window_threads):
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
    assert field.error == "Sign-in failed: Couldn't reach TCG+. Check the internet connection and try again in a while."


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
    assert _message(fake_page) == "Couldn't save it in Windows Credential Manager. The details are in the log."


def _vault_locked(services, monkeypatch, caplog):
    def broken():
        raise SecretVaultError("locked")

    monkeypatch.setattr(services.entries, "accounts", broken)
    caplog.set_level(logging.ERROR)


def test_store_cards_with_the_vault_locked_show_the_sign_in_button(fake_page, services, both, monkeypatch, caplog):
    _vault_locked(services, monkeypatch, caplog)
    view = _stores(fake_page, services)
    assert not _chips(view.control, "ran") and _buttons(view.control, "Register")
    assert any("TCG+ sessions unreadable" in r.getMessage() for r in caplog.records)


def test_players_tab_with_the_vault_locked_says_so(fake_page, services, both, monkeypatch, caplog):
    _vault_locked(services, monkeypatch, caplog)
    _players(fake_page, services)
    assert _message(fake_page) == "Windows Credential Manager couldn't be read or written. The details are in the log."
    assert any("TCG+ sessions unreadable" in r.getMessage() for r in caplog.records)


def test_the_sign_in_window_is_dressed_in_the_current_themes_colours_and_words():
    palette = themes.active()
    look = sign_in_window_look()
    assert look["bg"] == palette.surface and look["fg"] == palette.fg
    assert look["dim"] == palette.fg_dim and look["line"] == palette.outline
    assert look["close"] == "Close" and look["title"] and look["visit_title"] and look["loading"]


def test_a_signed_in_account_is_named_when_tcg_plus_gives_a_name_and_not_otherwise():
    assert _signed_in_text(TcgPlusAccount("Ana Pérez")) == "Signed in as Ana Pérez"
    assert _signed_in_text(TcgPlusAccount("")) == "Signed in"


@pytest.mark.regression
def test_a_token_being_typed_survives_another_players_sign_in(fake_page, services, listed, window_threads):
    """Every card is rebuilt when any sign-in starts or ends, and the rebuilt card got a new, empty token field:
    the token typed for one player vanished when another's window opened, and the answer of a check under way
    was written into the field that was gone."""
    view = _players(fake_page, services)
    _open_token(_card_of(view, "ana"))
    field = _token_field(_card_of(view, "ana"))
    field.value = "half-typed"
    _click_sign_in(fake_page, _card_of(view, "ran"))  # every card rebuilds: ana's button dims
    assert _token_field(_card_of(view, "ana")) is field and field.value == "half-typed"
    _finish_window()
    assert _token_field(_card_of(view, "ana")) is field


def test_a_token_field_closed_and_opened_again_starts_empty(fake_page, services, listed):
    view = _players(fake_page, services)
    _open_token(_card_of(view, "ana"))
    _token_field(_card_of(view, "ana")).value = "left behind"
    _open_token(_card_of(view, "ana"))
    _open_token(_card_of(view, "ana"))
    assert not _token_field(_card_of(view, "ana")).value
