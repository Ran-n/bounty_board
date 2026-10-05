#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:30.043161
Revised: 2026/10/04 16:56:05.449559

Geocoding, notification setup, start at logon and the scheduler.
"""

import threading

import pytest

from bounty_board.application.notification_setup import NotificationSetup
from bounty_board.application.ports.geocoding import GeocodeError
from bounty_board.application.ports.notify import NotifyError
from bounty_board.application.ports.settings import SMTP_PASSWORD, TELEGRAM_TOKEN
from bounty_board.application.ports.site import SourceError
from bounty_board.application.startup import StartAtLogon
from bounty_board.domain.geo import Coordinates
from tests.fakes import REG_URL, FakeAutostart, FakeChatFinder, FakeVault, page, regional


def seed(wired, *regionals):
    wired.source.pages = [page()]
    wired.source.regionals = {REG_URL: list(regionals)}
    wired.check.run()


# ---------------------------------------------------------------- geocoding


def test_fill_missing_caches_hits_and_misses(wired, uow):
    seed(wired, regional(venue="Elx, Spain"), regional(organizer="B", venue="Nowhere"))
    wired.geocoder.places = {"Elx, Spain": (38.26, -0.70)}
    assert wired.geocoding.missing() == ["Elx, Spain", "Nowhere"]
    assert wired.geocoding.fill_missing(threading.Event()) == 2
    with uow() as u:
        assert u.venues.known() == {"Elx, Spain": Coordinates(38.26, -0.70), "Nowhere": None}
    assert wired.geocoding.missing() == []


def test_fill_missing_stops_on_service_error_without_caching(wired):
    seed(wired, regional(venue="Elx, Spain"))
    wired.geocoder.error = GeocodeError("429")
    assert wired.geocoding.fill_missing(threading.Event()) == 0
    assert wired.geocoding.missing() == ["Elx, Spain"]


def test_fill_missing_honours_stop(wired):
    seed(wired, regional(venue="Elx, Spain"))
    stop = threading.Event()
    stop.set()
    assert wired.geocoding.fill_missing(stop) == 0


def test_home_set_and_clear(wired, settings):
    wired.geocoder.places = {"Vigo, Spain": (42.24, -8.72)}
    assert wired.geocoding.set_home("Vigo, Spain") == Coordinates(42.24, -8.72)
    assert settings.current.home.label == "Vigo, Spain" and settings.current.home.is_set
    assert wired.geocoding.set_home("Atlantis") is None and settings.current.home.label == "Vigo, Spain"
    wired.geocoding.clear_home()
    assert not settings.current.home.is_set


# ---------------------------------------------------------------- notification setup


def test_notification_setup(wired, settings):
    vault = FakeVault()
    setup = NotificationSetup(wired.dispatcher, vault, FakeChatFinder("77"), settings)
    assert not setup.has_smtp_password()
    setup.save_smtp_password("pw")
    setup.save_telegram_token("tok")
    assert vault.values == {SMTP_PASSWORD: "pw", TELEGRAM_TOKEN: "tok"} and setup.has_telegram_token()
    assert setup.detect_telegram_chat() == "77" and settings.current.telegram.chat_id == "77"
    assert setup.send_test().deliveries[0].ok and wired.notifier.sent[-1].title.endswith("it works!")


def test_detect_chat_none_or_error(wired, settings):
    assert NotificationSetup(wired.dispatcher, FakeVault(), FakeChatFinder(""), settings).detect_telegram_chat() == ""
    assert settings.current.telegram.chat_id == ""
    with pytest.raises(NotifyError):
        NotificationSetup(
            wired.dispatcher, FakeVault(), FakeChatFinder(error=NotifyError("x")), settings
        ).detect_telegram_chat()


# ---------------------------------------------------------------- start at logon


def test_start_at_logon_set_and_sync(settings):
    auto = FakeAutostart()
    startup = StartAtLogon(auto, settings)
    startup.set(True)
    assert auto.enabled and settings.current.start_at_logon
    auto.enabled = False  # entry removed or stale
    startup.sync()
    assert auto.calls[-1] == "enable"
    startup.set(False)
    startup.sync()
    assert not auto.enabled and auto.calls == ["enable", "enable", "disable"]


# ---------------------------------------------------------------- scheduler


def test_check_due_rules(wired, clock, settings):
    assert wired.scheduler.check_due()
    seed(wired, regional())
    assert not wired.scheduler.check_due()
    clock.advance(hours=6)
    assert wired.scheduler.check_due()
    wired.source.pages = SourceError("offline")
    wired.check.run()
    clock.advance(minutes=10)
    assert not wired.scheduler.check_due()
    clock.advance(minutes=6)
    assert wired.scheduler.check_due()


def test_run_once_checks_then_sends_timed_alerts(wired, clock):
    wired.source.pages = [page()]
    wired.source.regionals = {REG_URL: [regional()]}
    events = []
    wired.scheduler.subscribe(lambda: events.append("changed"))
    wired.scheduler.run_once()
    assert wired.board.last_run() is not None and events
    clock.now = clock.now.replace(month=11, day=20)
    wired.scheduler.run_once()  # interval has passed: checks again, and the check adds the due reminder
    assert any(n.kind == "reminder" for n in wired.board.notifications())


def test_trigger_forces_a_check(wired):
    seed(wired, regional())
    wired.scheduler.trigger_check()
    wired.scheduler.run_once()
    assert wired.board.last_run().id == 2


def test_thread_starts_and_stops_cleanly(wired):
    wired.source.pages = [page()]
    done = threading.Event()
    wired.scheduler.subscribe(done.set)
    wired.scheduler.start()
    assert done.wait(5)
    wired.scheduler.stop(timeout=5)
    assert not wired.scheduler.checking


def test_loop_survives_and_reports_unexpected_errors(wired):
    calls = []

    def boom():
        calls.append(1)
        raise RuntimeError("db locked")

    wired.scheduler.run_once = boom
    reported = threading.Event()
    wired.scheduler.subscribe(reported.set)
    wired.scheduler.start()
    assert reported.wait(5)
    wired.scheduler.stop(timeout=5)
    assert "db locked" in wired.scheduler.last_error and len(calls) >= 1
