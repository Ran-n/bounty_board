#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/11 09:18:59.893411
Revised: 2026/11/11 09:18:59.893411

The licence screen and the window around it: the screen in place of the tabs until the app is licensed, every
answer from the licence server in words, the tabs back once a key is activated, the screen back when the
licence stops holding, and the licence in the Settings tab.
"""

import asyncio
import datetime as dt
from types import SimpleNamespace
from unittest.mock import AsyncMock

import flet as ft
import pytest

from bounty_board import i18n
from bounty_board.domain.licence import LicenceKind, LicenceStatus
from bounty_board.ui.app import DesktopApp
from bounty_board.ui.views.licence import SUPPORT_EMAIL, LicenceScreen, licence_lines, status_text
from bounty_board.ui.views.settings import SettingsView
from tests.licence_fakes import CANONICAL, KEY, OTHER_KEY, FakeClavren, FakeLicenceRecord, MemoryLicenceStore
from tests.licence_fakes import make_licence as _make_licence
from tests.ui.conftest import texts, walk

pytestmark = pytest.mark.ui


@pytest.fixture
def clavren(clock):
    return FakeClavren(clock)


@pytest.fixture
def store():
    return MemoryLicenceStore()


@pytest.fixture
def licence(clock, clavren, store):
    """Not activated: the app's first start on this computer."""
    return _make_licence(clock, clavren, store)


def screen(fake_page, services) -> tuple[LicenceScreen, list]:
    unlocked = []
    return LicenceScreen(fake_page, services, on_licensed=lambda: unlocked.append(True)), unlocked


def message(view: LicenceScreen) -> str:
    return view._message.value


def type_key(view: LicenceScreen, key: str) -> None:
    view._key.value = key
    view._activate()


# --- the screen ----------------------------------------------------------------------------------------------


def test_a_new_computer_is_asked_for_its_key(fake_page, services):
    view, _ = screen(fake_page, services)
    assert message(view) == status_text(LicenceStatus(LicenceKind.NEEDS_ACTIVATION))
    assert view._key.autofocus and not view._check_button.visible
    assert any(SUPPORT_EMAIL in text for text in texts(view.control))


def test_a_good_key_unlocks(fake_page, services, clavren):
    view, unlocked = screen(fake_page, services)
    type_key(view, KEY.lower())
    assert unlocked == [True]
    assert services.licence.status().licensed


def test_pressing_enter_in_the_field_activates(fake_page, services):
    view, unlocked = screen(fake_page, services)
    view._key.value = KEY
    view._key.on_submit(None)
    assert unlocked == [True]


def test_a_malformed_key_is_refused_at_once(fake_page, services, clavren):
    view, unlocked = screen(fake_page, services)
    type_key(view, "BRN-12")
    assert unlocked == [] and clavren.calls == []
    assert message(view) == status_text(LicenceStatus(LicenceKind.INVALID_KEY))


@pytest.mark.parametrize(
    ("setup", "kind"),
    [
        (lambda c: None, LicenceKind.INVALID_KEY),
        (lambda c: setattr(c.licences[CANONICAL], "device", "another"), LicenceKind.ALREADY_ACTIVATED_ELSEWHERE),
        (lambda c: setattr(c.licences[CANONICAL], "revoked", True), LicenceKind.REVOKED),
        (lambda c: setattr(c, "product_active", False), LicenceKind.PRODUCT_UNAVAILABLE),
        (lambda c: setattr(c, "down", True), LicenceKind.UNREACHABLE),
    ],
)
def test_each_refusal_is_said_in_words_and_the_field_works_again(fake_page, services, clavren, setup, kind):
    setup(clavren)
    view, unlocked = screen(fake_page, services)
    type_key(view, OTHER_KEY if kind is LicenceKind.INVALID_KEY else KEY)
    assert unlocked == []
    assert message(view) == status_text(LicenceStatus(kind))
    assert view._message.color is not None, "shown as a problem"
    assert not view._key.disabled and not view._activate_button.disabled and not view._busy.visible


def test_rate_limited_says_how_many_minutes(fake_page, services, clavren):
    clavren.answers.append((429, {"error": "rate_limited"}, 600))
    view, _ = screen(fake_page, services)
    type_key(view, KEY)
    assert message(view) == "Too many attempts. Try again in 10 min."


def test_the_field_is_busy_while_the_server_answers(fake_page, services, held_work):
    view, _ = screen(fake_page, services)
    type_key(view, KEY)
    assert view._busy.visible and view._key.disabled and view._activate_button.disabled
    held_work.run()
    assert not view._busy.visible


def test_a_licence_that_cant_be_saved_says_so(fake_page, services, store):
    store.fail_saves = True
    view, unlocked = screen(fake_page, services)
    type_key(view, KEY)
    assert unlocked == []
    assert message(view) == i18n.t("licence.save_failed", email=SUPPORT_EMAIL)


def test_a_bug_while_activating_is_said_as_one(fake_page, services, monkeypatch, caplog):
    monkeypatch.setattr(services.licence, "activate", lambda key: 1 / 0)
    view, _ = screen(fake_page, services)
    type_key(view, KEY)
    assert "ZeroDivisionError" in caplog.text
    assert message(view) not in ("", status_text(LicenceStatus(LicenceKind.NEEDS_ACTIVATION)))


@pytest.fixture
def needs_check(services, clock, clavren):
    """Activated, then thirty days without internet."""
    services.licence.activate(KEY)
    clock.advance(days=31)
    assert services.licence.status().kind is LicenceKind.NEEDS_CHECK


def test_a_licence_to_confirm_offers_check_now(fake_page, services, needs_check):
    view, unlocked = screen(fake_page, services)
    assert view._check_button.visible
    assert message(view) == status_text(LicenceStatus(LicenceKind.NEEDS_CHECK))
    view._check_now()
    assert unlocked == [True]


def test_check_now_offline_says_so(fake_page, services, needs_check, clavren):
    clavren.down = True
    view, unlocked = screen(fake_page, services)
    view._check_now()
    assert unlocked == [] and message(view) == i18n.t("licence.check_failed")


def test_check_now_finding_the_licence_revoked_says_so_and_takes_a_new_key(fake_page, services, needs_check, clavren):
    clavren.licences[CANONICAL].revoked = True
    view, unlocked = screen(fake_page, services)
    view._check_now()
    assert unlocked == [] and message(view) == status_text(LicenceStatus(LicenceKind.REVOKED))
    assert not view._check_button.visible


def test_an_expired_licence_says_when_it_ended(fake_page, services, clock, clavren):
    ends = clock() + dt.timedelta(days=2)
    clavren.licences[CANONICAL] = FakeLicenceRecord(expires_at=ends)
    services.licence.activate(KEY)
    clock.advance(days=3)
    services.licence.check()
    view, _ = screen(fake_page, services)
    assert i18n.format_date(ends.astimezone(), "date") in message(view)


@pytest.mark.parametrize("code", sorted(i18n.LANGUAGES))
@pytest.mark.parametrize("kind", list(LicenceKind))
def test_every_outcome_has_words_in_every_language(code, kind):
    i18n.choose(code)
    try:
        text = status_text(LicenceStatus(kind, retry_after=dt.timedelta(minutes=3)))
        assert text and "licence.status" not in text and "{" not in text
        if kind not in (LicenceKind.LICENSED, LicenceKind.NEEDS_ACTIVATION, LicenceKind.NEEDS_CHECK):
            assert text != status_text(LicenceStatus(LicenceKind.NEEDS_ACTIVATION))
    finally:
        i18n.choose("en")


# --- the window ----------------------------------------------------------------------------------------------


@pytest.fixture
def window():
    return SimpleNamespace(
        width=None,
        height=None,
        left=None,
        top=None,
        maximized=False,
        minimized=False,
        visible=True,
        prevent_close=True,
        destroy=AsyncMock(),
        to_front=AsyncMock(),
        on_event=None,
    )


def started(services, fake_page, window, start_hidden=False) -> DesktopApp:
    fake_page.window = window
    fake_page.title = ""
    fake_page.controls = []
    desktop = DesktopApp(services, start_hidden=start_hidden)
    asyncio.run(desktop.main(fake_page))
    fake_page.run_task = lambda handler: asyncio.run(handler())
    return desktop


def test_unlicensed_the_window_holds_the_licence_screen(services, fake_page, window):
    desktop = started(services, fake_page, window)
    assert desktop._shell is None and desktop._licence_screen is not None
    assert fake_page.controls == [desktop._licence_screen.control]


def test_unlicensed_the_window_shows_even_when_started_for_the_tray(services, fake_page, window, caplog):
    with caplog.at_level("INFO"):
        started(services, fake_page, window, start_hidden=True)
    assert window.visible is True
    assert "not licensed: showing the licence screen" in caplog.text


def test_licensed_and_started_for_the_tray_the_window_stays_hidden(services, fake_page, window):
    services.licence.activate(KEY)
    desktop = started(services, fake_page, window, start_hidden=True)
    assert window.visible is False and desktop._shell is not None


def test_activating_opens_the_tabs_and_lets_the_scheduler_run(services, fake_page, window, monkeypatch):
    resumed = []
    monkeypatch.setattr(services.scheduler, "resume", lambda: resumed.append(True))
    desktop = started(services, fake_page, window)
    desktop._licence_screen._key.value = KEY
    desktop._licence_screen._activate()
    assert desktop._shell is not None and desktop._licence_screen is None
    assert fake_page.controls == [desktop._shell.control]
    assert resumed == [True]


def test_a_licence_revoked_while_running_brings_the_screen_back(services, fake_page, window, clavren, clock):
    services.licence.activate(KEY)
    desktop = started(services, fake_page, window, start_hidden=True)
    services.settings.update(lambda s: setattr(s.view.regionals, "query", ""))
    desktop._shell._tabs[0][2]._search.value = "porto"
    clavren.licences[CANONICAL].revoked = True
    clock.advance(days=1)
    heard = []
    services.licence_checks.subscribe(heard.append)
    services.licence_checks._reported = LicenceKind.LICENSED
    services.licence_checks.run_once()
    assert [s.kind for s in heard] == [LicenceKind.REVOKED]
    assert desktop._shell is None and desktop._licence_screen is not None
    assert window.visible is True, "shown from the tray: alerts stopped"
    assert services.settings.current.view.regionals.query == "porto", "the tabs' state was saved first"
    assert message(desktop._licence_screen) == status_text(LicenceStatus(LicenceKind.REVOKED))


def test_a_licence_confirmed_in_the_background_opens_the_tabs(services, fake_page, window, needs_check, monkeypatch):
    monkeypatch.setattr(services.scheduler, "resume", lambda: None)
    desktop = started(services, fake_page, window)
    services.licence_checks._reported = LicenceKind.NEEDS_CHECK
    services.licence_checks.run_once()
    assert desktop._shell is not None


def test_a_change_that_changes_nothing_rebuilds_nothing(services, fake_page, window):
    desktop = started(services, fake_page, window)
    before = desktop._licence_screen
    asyncio.run(desktop._apply_licence())
    assert desktop._licence_screen is before


def test_a_language_change_relabels_the_licence_screen(services, fake_page, window):
    desktop = started(services, fake_page, window)
    i18n.choose("es")  # as the container's language listener does on a settings change
    try:
        desktop._on_settings_change(services.settings.current)
        assert desktop._licence_screen._activate_button.content == "Activar"
        assert fake_page.controls == [desktop._licence_screen.control]
    finally:
        i18n.choose("en")


def test_a_theme_change_rebuilds_the_licence_screen(services, fake_page, window):
    desktop = started(services, fake_page, window)
    before = desktop._licence_screen
    services.settings.update(lambda s: setattr(s, "theme", "nord"))
    assert desktop._licence_screen is not before and desktop._shell is None


def test_closing_from_the_licence_screen_quits_cleanly(services, fake_page, window):
    desktop = started(services, fake_page, window)
    asyncio.run(desktop._on_window_event(SimpleNamespace(type=ft.WindowEventType.CLOSE)))
    window.destroy.assert_awaited_once()


# --- the Settings tab ------------------------------------------------------------------------------------------


def _settings_texts(fake_page, services) -> list[str]:
    view = SettingsView(fake_page, services)
    view.refresh()
    return texts(view.control)


def test_settings_show_a_permanent_licence_and_how_long_it_runs_offline(fake_page, services, clock):
    services.licence.activate(KEY)
    shown = _settings_texts(fake_page, services)
    assert "Licence".upper() in shown or "LICENCE" in shown
    assert "Active · permanent" in shown
    until = i18n.format_date((clock() + dt.timedelta(days=30)).astimezone(), "date")
    assert any(text.startswith("Works without internet until") and until in text for text in shown)


def test_settings_show_a_test_licence_until_its_date(fake_page, services, clock, clavren):
    ends = clock() + dt.timedelta(days=60)
    clavren.licences[CANONICAL] = FakeLicenceRecord(test=True, expires_at=ends)
    services.licence.activate(KEY)
    date = i18n.format_date(ends.astimezone(), "date")
    assert f"Test licence · ends on {date}" in _settings_texts(fake_page, services)


def test_settings_warn_when_the_offline_days_are_running_out(fake_page, services, clock, clavren):
    services.licence.activate(KEY)
    clavren.down = True
    clock.advance(days=26)
    lines = licence_lines(services)
    warning = [c for c in lines if isinstance(c, ft.Text) and c.value.startswith("Connect to the internet")]
    assert warning and warning[0].color is not None


def test_settings_say_when_the_licence_doesnt_hold(fake_page, services, clock):
    services.licence.activate(KEY)
    clock.advance(days=31)
    assert status_text(LicenceStatus(LicenceKind.NEEDS_CHECK)) in _settings_texts(fake_page, services)


def test_the_settings_licence_has_an_icon(fake_page, services):
    services.licence.activate(KEY)
    assert any(isinstance(c, ft.Icon) for line in licence_lines(services) for c in walk(line))


def test_after_a_refusal_the_key_field_has_the_focus_again(fake_page, services, clavren):
    view, _ = screen(fake_page, services)
    type_key(view, "BRN-12")
    fake_page.run_task.assert_called_with(view._key.focus)
    fake_page.run_task.reset_mock()
    type_key(view, OTHER_KEY)
    fake_page.run_task.assert_called_with(view._key.focus)


def test_refocusing_after_the_window_closed_is_skipped(fake_page, services, caplog):
    fake_page.run_task.side_effect = RuntimeError("session closed")
    view, _ = screen(fake_page, services)
    with caplog.at_level("INFO"):
        type_key(view, "BRN-12")
    assert "key field not focused" in caplog.text


def test_a_licence_without_an_offline_date_shows_no_offline_line(services, monkeypatch):
    monkeypatch.setattr(services.licence, "status", lambda: LicenceStatus(LicenceKind.LICENSED))
    assert len(licence_lines(services)) == 1
