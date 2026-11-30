#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 12:00:00.000000
Revised: 2026/11/15 00:18:28.151362

Slow work kept off the UI: the helper that runs it on a named thread, and the buttons that used to wait for the
network inside their click handler (Set home, Detect chat, Send test, a pasted TCG+ token), each dimmed while
it runs. Also the once-only vault notice, buttons that dim when disabled, and the checking flags set before
the scheduler is asked.
"""

import ast
import asyncio
import dataclasses
import logging
import threading
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import MagicMock

import flet as ft
import pytest

import bounty_board.ui as ui_package
from bounty_board.application.notification_setup import NotificationSetup
from bounty_board.application.ports.notify import NotifyError
from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store_entries import SignedOutError
from bounty_board.domain.store_entries import TcgPlusAccount
from bounty_board.ui import background
from bounty_board.ui import toolkit as tk
from bounty_board.ui.loader import LOAD_THREAD
from bounty_board.ui.shell import Shell
from bounty_board.ui.views.alerts import AlertsView
from bounty_board.ui.views.players import PlayersView
from bounty_board.ui.views.products import ProductsView
from bounty_board.ui.views.settings.channels import channels_section
from bounty_board.ui.views.settings.place_system import GEOCODE_THREAD, home_section
from bounty_board.ui.views.stores import StoresView
from tests.fakes import FakeChatFinder, FakeVault
from tests.ui.conftest import run_off_loop, walk

pytestmark = pytest.mark.ui

REAL_START, REAL_DELIVER = background._start, background._deliver
"""The helper's own thread start and hand-over, before the fixtures swap in inline ones."""
BUG = "Something went wrong inside the app. The details are in the log."
VAULT = "Windows Credential Manager couldn't be read or written. The details are in the log."


class Held(list):
    """Background work waiting for the test to run it: the state while the thread is busy."""

    def run(self) -> None:
        while self:
            run_off_loop(self.pop(0)[1])


@pytest.fixture(autouse=True)
def unmounted_controls(monkeypatch):
    """The controls aren't on a real page here, so their own ``update`` has nothing to send."""
    for kind in (ft.TextField, ft.Container, ft.TextButton, ft.Button):
        monkeypatch.setattr(kind, "update", lambda self: None)


@pytest.fixture
def held(monkeypatch):
    queue = Held()
    monkeypatch.setattr(
        background,
        "_start",
        lambda name, target: queue.append((name, target)) if name != LOAD_THREAD else run_off_loop(target),
    )
    return queue


def _shown(fake_page) -> str:
    return fake_page.show_dialog.call_args.args[0].content.value


def _button(control, text):
    return next(c for c in walk(control) if isinstance(c, ft.Button | ft.TextButton) and c.content == text)


def _field(control, label) -> ft.TextField:
    return next(c for c in walk(control) if isinstance(c, ft.TextField) and c.label == label)


# ------------------------------------------------------------------ the helper


@pytest.mark.regression
def test_work_runs_on_a_named_thread_and_the_outcome_comes_back_on_the_page_loop(monkeypatch):
    """Sync Flet handlers run on the UI loop, so waiting for a server inside one froze the whole window."""
    monkeypatch.setattr(background, "_start", REAL_START)
    monkeypatch.setattr(background, "_deliver", REAL_DELIVER)
    tasks, seen, outcome = [], [], []
    page = SimpleNamespace(run_task=tasks.append)
    background.run_off_ui(
        page,
        "bounty-board-test-work",
        lambda: seen.append(threading.current_thread().name) or 42,
        lambda result, error: outcome.append((result, error)),
    )
    for thread in threading.enumerate():
        if thread.name == "bounty-board-test-work":
            thread.join(5)
    assert seen == ["bounty-board-test-work"] and outcome == []  # done waits for the page's loop
    asyncio.run(tasks[0]())
    assert outcome == [(42, None)]


@pytest.mark.regression
def test_a_bug_in_the_work_is_logged_in_full_and_still_reported(caplog):
    """An exception on the worker would end the thread silently and leave the control dimmed for good."""
    outcome = []

    def broken():
        raise ValueError("boom")

    with caplog.at_level(logging.WARNING, "bounty_board.ui.background"):
        background.run_off_ui(SimpleNamespace(), "bounty-board-x", broken, lambda r, e: outcome.append((r, e)))
    assert isinstance(outcome[0][1], ValueError) and outcome[0][0] is None
    assert any(r.levelno == logging.ERROR and r.exc_info for r in caplog.records)


def test_an_expected_failure_is_a_warning_without_a_traceback(caplog):
    outcome = []

    def refused():
        raise NotifyError("no")

    with caplog.at_level(logging.WARNING, "bounty_board.ui.background"):
        background.run_off_ui(
            SimpleNamespace(), "bounty-board-x", refused, lambda r, e: outcome.append(e), expected=(NotifyError,)
        )
    assert isinstance(outcome[0], NotifyError)
    assert [r.levelno for r in caplog.records] == [logging.WARNING]


@pytest.mark.regression
def test_a_closed_window_is_logged_not_raised(monkeypatch, caplog):
    """The window may close while the thread waits; handing the outcome to a dead page must not crash the thread."""
    monkeypatch.setattr(background, "_deliver", REAL_DELIVER)

    def closed(task):
        raise RuntimeError("session closed")

    with caplog.at_level(logging.INFO, "bounty_board.ui.background"):
        background.run_off_ui(SimpleNamespace(run_task=closed), "bounty-board-x", lambda: 1, lambda r, e: None)
    assert "window already closed" in caplog.text


# ------------------------------------------------------------------ Set home


@pytest.mark.regression
def test_set_home_looks_the_place_up_off_the_ui_with_the_button_dimmed(fake_page, services, wired, held):
    """Set home called the geocoder inside the click handler and froze the window until it answered."""
    wired.geocoder.places["Vigo, Spain"] = (42.24, -8.72)
    section = home_section(fake_page, services)
    _field(section, "Home (city, country)").value = "Vigo, Spain"
    _button(section, "Set").on_click(None)
    assert _button(section, "Set").disabled and not services.settings.current.home.is_set
    assert [name for name, _ in held] == [GEOCODE_THREAD]
    held.run()
    assert services.settings.current.home.is_set and not _button(section, "Set").disabled


@pytest.mark.regression
def test_set_home_with_a_bug_in_the_lookup_says_so_and_undims_the_button(fake_page, services, monkeypatch):
    def broken(place):
        raise RuntimeError("boom")

    monkeypatch.setattr(services.geocoding, "set_home", broken)
    section = home_section(fake_page, services)
    field = _field(section, "Home (city, country)")
    field.value = "Vigo, Spain"
    _button(section, "Set").on_click(None)
    assert field.error == BUG and not _button(section, "Set").disabled


# ------------------------------------------------------------------ Detect chat


def _channels(fake_page, services, wired, finder):
    setup = NotificationSetup(wired.dispatcher, FakeVault(), finder)
    return channels_section(fake_page, dataclasses.replace(services, notification_setup=setup))


@pytest.mark.regression
def test_detecting_the_chat_asks_telegram_off_the_ui_with_the_button_dimmed(fake_page, services, wired, held):
    """Detect called Telegram inside the click handler (Settings and Players) and froze the window."""
    section = _channels(fake_page, services, wired, FakeChatFinder("4242"))
    detect = _button(section, "Detect from last message")
    detect.update = lambda: None
    detect.on_click(SimpleNamespace(control=detect))
    assert detect.disabled and _field(section, "Chat ID").value != "4242"
    held.run()
    assert not detect.disabled and _field(section, "Chat ID").value == "4242"


@pytest.mark.regression
def test_detecting_the_chat_with_a_bug_says_so_and_undims_the_button(fake_page, services, wired):
    section = _channels(fake_page, services, wired, FakeChatFinder(error=RuntimeError("boom")))
    detect = _button(section, "Detect from last message")
    detect.update = lambda: None
    detect.on_click(SimpleNamespace(control=detect))
    assert _shown(fake_page) == BUG and not detect.disabled


# ------------------------------------------------------------------ Send test


@pytest.mark.regression
def test_the_alerts_tab_sends_its_test_off_the_ui_with_the_button_dimmed(fake_page, services, wired, held):
    """Send test waited for SMTP and Telegram inside the click handler and froze the window."""
    view = AlertsView(fake_page, services)
    view.refresh()
    view._send_test(None)
    assert view._test.disabled and not fake_page.show_dialog.called
    held.run()
    assert not view._test.disabled and fake_page.show_dialog.called


@pytest.mark.regression
def test_a_players_test_is_sent_off_the_ui_with_the_button_dimmed(fake_page, services, held, monkeypatch):
    monkeypatch.setattr(ft.Container, "update", lambda self: None)
    player = services.players.add()
    services.players.set_field(player.id, "email", "ana@x.test")
    view = PlayersView(fake_page, services)
    view.refresh()
    card = view._list.controls[0]
    next(c for c in walk(card) if isinstance(c, ft.Switch) and c.label == "Email alerts").on_change(
        SimpleNamespace(control=SimpleNamespace(value=True))
    )
    test = _button(card, "Send test")
    test.update = lambda: None
    test.on_click(None)
    assert test.disabled and not fake_page.show_dialog.called
    held.run()
    assert not test.disabled and _shown(fake_page).startswith("Test sent on: Email")


@pytest.mark.regression
def test_a_players_test_that_fails_unexpectedly_says_so_and_undims_the_button(
    fake_page, services, held, monkeypatch, caplog
):
    player = services.players.add()
    services.players.set_field(player.id, "email", "ana@x.test")
    view = PlayersView(fake_page, services)
    view.refresh()
    card = view._list.controls[0]
    next(c for c in walk(card) if isinstance(c, ft.Switch) and c.label == "Email alerts").on_change(
        SimpleNamespace(control=SimpleNamespace(value=True))
    )

    def broken(player_id):
        raise RuntimeError("smtp exploded")

    monkeypatch.setattr(services.notification_setup, "send_player_test", broken)
    test = _button(card, "Send test")
    test.update = lambda: None
    test.on_click(None)
    with caplog.at_level(logging.ERROR, "bounty_board.ui.background"):
        held.run()
    assert not test.disabled and _shown(fake_page) == BUG


# ------------------------------------------------------------------ pasted token


@pytest.fixture
def token_field(fake_page, services):
    player = services.players.add()
    services.players.set_field(player.id, "username", "ana")
    view = PlayersView(fake_page, services)
    view.refresh()
    _button(view._list.controls[0], "Use a token").on_click(None)
    field = _field(view._list.controls[0], "Session token")
    field.update = lambda: None
    return field


@pytest.mark.regression
def test_a_rejected_token_is_sent_once_though_enter_fires_submit_then_blur(services, monkeypatch, token_field):
    """Enter fired on_submit and then on_blur, so a refused token made the TCG+ call (and showed the error) twice."""
    calls = []

    def refuse(player_id, token):
        calls.append(token)
        raise SignedOutError("no")

    monkeypatch.setattr(services.entries, "sign_in_with_token", refuse)
    token_field.value = "bad"
    token_field.on_submit(None)
    token_field.on_blur(None)
    assert calls == ["bad"] and token_field.error == "TCG+ didn't accept this token."
    assert not token_field.disabled
    token_field.value = "better"  # an edited token is worth trying
    token_field.on_blur(None)
    assert calls == ["bad", "better"]


@pytest.mark.regression
def test_a_token_that_failed_offline_can_be_sent_again_unchanged(services, monkeypatch, token_field):
    """Every token sent was remembered as tried: one that failed only because TCG+ couldn't be reached had to be
    edited before the app would try it again."""
    calls = []

    def offline(player_id, token):
        calls.append(token)
        raise SourceError("offline")

    monkeypatch.setattr(services.entries, "sign_in_with_token", offline)
    token_field.value = "good"
    token_field.on_submit(None)
    token_field.on_submit(None)
    assert calls == ["good", "good"] and token_field.error


@pytest.mark.regression
def test_a_token_is_checked_off_the_ui_with_the_field_dimmed(services, monkeypatch, held, token_field):
    """Pasting a token called TCG+ inside the event handler and froze the window until it answered."""
    calls = []
    monkeypatch.setattr(services.entries, "sign_in_with_token", lambda *a: calls.append(a) or TcgPlusAccount("Ana"))
    token_field.value = "token-2"
    token_field.on_submit(None)
    token_field.on_blur(None)  # the same Enter: nothing more to send while it is out
    assert token_field.disabled and calls == [] and len(held) == 1
    held.run()
    assert len(calls) == 1 and not token_field.disabled


# ------------------------------------------------------------------ disabled look


@pytest.mark.regression
def test_a_coloured_button_dims_when_disabled():
    """bgcolor/color set straight on a Flet 0.85 button are one colour for every state: Cancel entry never looked
    disabled while the request ran."""
    style = tk.coloured_button("#cc0000", "#ffffff")
    assert style.bgcolor[ft.ControlState.DEFAULT] == "#cc0000"
    assert style.bgcolor[ft.ControlState.DISABLED] != style.bgcolor[ft.ControlState.DEFAULT]
    assert style.color[ft.ControlState.DISABLED] != style.color[ft.ControlState.DEFAULT]


@pytest.mark.regression
def test_no_button_in_the_ui_sets_a_fixed_colour_next_to_disabled():
    """The same defect anywhere else: a button with bgcolor/color of its own can't show that it is disabled."""
    offenders = []
    for path in Path(ui_package.__file__).parent.rglob("*.py"):
        for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
            if isinstance(node, ast.Call) and getattr(node.func, "attr", "").endswith("Button"):
                names = {k.arg for k in node.keywords}
                if "disabled" in names and names & {"bgcolor", "color"}:
                    offenders.append(f"{path.name}:{node.lineno}")
    assert offenders == []


# ------------------------------------------------------------------ vault notice


@pytest.mark.regression
def test_a_failure_notice_speaks_once_until_a_success_in_between(fake_page):
    """The vault failure was shown again on every redraw of the tab."""
    notice = tk.FailureNotice(fake_page)
    notice.failed("down")
    notice.failed("down")
    assert fake_page.show_dialog.call_count == 1
    notice.succeeded()
    notice.failed("down")
    assert fake_page.show_dialog.call_count == 2


def _locked(services, monkeypatch):
    state = {"locked": True}
    real = services.entries.accounts

    def accounts():
        if state["locked"]:
            raise SecretVaultError("locked")
        return real()

    monkeypatch.setattr(services.entries, "accounts", accounts)
    return state


@pytest.mark.regression
def test_the_players_tab_reports_a_locked_vault_once_per_failure(fake_page, services, monkeypatch):
    state = _locked(services, monkeypatch)
    services.players.add()
    view = PlayersView(fake_page, services)
    view.refresh()
    view.refresh()
    assert fake_page.show_dialog.call_count == 1 and _shown(fake_page) == VAULT
    state["locked"] = False
    view.refresh()
    state["locked"] = True
    view.refresh()
    assert fake_page.show_dialog.call_count == 2


@pytest.mark.regression
def test_the_stores_tab_says_why_nobody_is_signed_in_when_the_vault_is_locked(fake_page, services, monkeypatch):
    """Stores and Map only logged a locked vault, so the user was just told to sign in first."""
    state = _locked(services, monkeypatch)
    view = StoresView(fake_page, services)
    view.refresh()
    view.refresh()
    assert fake_page.show_dialog.call_count == 1 and _shown(fake_page) == VAULT
    state["locked"] = False
    view.refresh()
    state["locked"] = True
    view.refresh()
    assert fake_page.show_dialog.call_count == 2


# ------------------------------------------------------------------ checking flags


@pytest.mark.regression
def test_the_header_check_sets_checking_before_it_asks_the_scheduler(fake_page, services, monkeypatch):
    """The flag was set after the trigger, so a check that finished first left the spinner on for good."""
    seen = []
    monkeypatch.setattr(services.scheduler, "trigger_check", lambda: seen.append(services.scheduler.checking))
    Shell(fake_page, services).check_now()
    assert seen == [True]


@pytest.mark.regression
def test_the_products_check_sets_checking_before_it_asks_the_scheduler(fake_page, services, monkeypatch):
    seen = []
    monkeypatch.setattr(
        services.scheduler, "trigger_products_check", lambda: seen.append(services.scheduler.checking_products)
    )
    ProductsView(fake_page, services).check_now()
    assert seen == [True]


# ---------------------------------------------- Detect into a card rebuilt meanwhile, and cancelling a sign-in


@pytest.mark.regression
def test_a_chat_detected_for_a_player_lands_in_the_card_on_screen(fake_page, services, held, monkeypatch):
    """A card is built again while Telegram answers (every sign-in starts or ends). The chat was saved into the card
    that was pressed, so the card on screen showed an empty field and never the "Chat found" confirmation."""
    monkeypatch.setattr(services.notification_setup, "find_telegram_chat", lambda: "4242")
    ana = services.players.add()
    view = PlayersView(fake_page, services)
    view.refresh()
    pressed = next(c for c in walk(view.control) if isinstance(c, ft.TextField) and c.label == "Telegram chat ID")
    button = pressed.suffix_icon
    button.update = pressed.update = lambda: None
    button.on_click(SimpleNamespace(control=button))
    view._ask(ana.id)  # the card is built again while Telegram answers
    view._ask(None)
    held.run()
    shown = next(c for c in walk(view.control) if isinstance(c, ft.TextField) and c.label == "Telegram chat ID")
    assert shown is not pressed and shown.value == "4242"
    assert services.players.all()[0].telegram_chat_id == "4242"
    assert _shown(fake_page) == "Chat found and saved."


@pytest.mark.regression
def test_a_chat_detected_for_a_player_deleted_meanwhile_is_not_announced(fake_page, services, held, monkeypatch):
    """The player is gone when Telegram answers: nothing is saved and nothing is announced as found."""
    monkeypatch.setattr(services.notification_setup, "find_telegram_chat", lambda: "4242")
    ana = services.players.add()
    view = PlayersView(fake_page, services)
    view.refresh()
    button = next(c for c in walk(view.control) if isinstance(c, ft.TextField) and c.label == "Telegram chat ID")
    button = button.suffix_icon
    button.update = lambda: None
    button.on_click(SimpleNamespace(control=button))
    services.players.delete(ana.id)
    view.refresh()
    fake_page.show_dialog.reset_mock()
    held.run()
    fake_page.show_dialog.assert_not_called()
    assert services.players.all() == []


@pytest.mark.regression
def test_cancelling_the_sign_in_window_closes_it_off_the_ui_with_cancel_dimmed(fake_page, services, held, monkeypatch):
    """Cancel closed the TCG+ window on the UI loop, which blocked the window for up to 5 s while its process ended."""
    ana = services.players.add()
    close = MagicMock()
    monkeypatch.setattr(services.entries, "close_sign_in_window", close)
    view = PlayersView(fake_page, services)
    view._accounts._waiting = ana.id  # the sign-in window is open for this player
    view.refresh()
    cancel = next(c for c in walk(view.control) if isinstance(c, ft.TextButton) and c.content == "Cancel")
    cancel.on_click(None)
    close.assert_not_called()
    assert next(c for c in walk(view.control) if isinstance(c, ft.TextButton) and c.content == "Cancel").disabled
    held.run()
    close.assert_called_once_with()
    assert not next(c for c in walk(view.control) if isinstance(c, ft.TextButton) and c.content == "Cancel").disabled
