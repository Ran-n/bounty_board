#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:22.609517
Revised: 2026/11/15 00:18:15.381992

The scheduler under failure: back-off after a crashed check, the header's error staying until fixed,
one lookup thread at a time, and the new-version check after the event check, its failures kept out of the
header.
"""

import logging
import threading

import pytest

from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.updates import ReleaseFeedError
from bounty_board.application.updates import UpdateChecker
from tests.fakes import HOME, FakeReleaseFeed, page

SCHEDULER_LOGGER = "bounty_board.application.scheduler"
BUG = "Something went wrong inside the app. The details are in the log."
STORE_DOWN = "Store events: Couldn't reach TCG+. Check the internet connection and try again in a while."


def checked_once(wired):
    """A finished check, so that only the requested store search is due."""
    wired.source.pages = [page()]
    wired.source.regionals = {}
    wired.check.run()


@pytest.mark.regression
def test_a_check_that_crashes_backs_off_instead_of_retrying_every_tick(wired, clock, monkeypatch, caplog):
    """A crashed check left its run unclosed, which the run log doesn't return, so the 15-minute back-off never
    applied and a full check ran at every 60-second tick."""
    calls = []

    def crash():
        calls.append(1)
        raise RuntimeError("db locked")

    monkeypatch.setattr(wired.check, "run", crash)
    with caplog.at_level(logging.ERROR, SCHEDULER_LOGGER):
        wired.scheduler.run_once()
    assert calls == [1] and wired.scheduler.last_error == BUG
    assert any(r.name == SCHEDULER_LOGGER and r.levelno == logging.ERROR and r.exc_info for r in caplog.records)
    clock.advance(minutes=1)
    assert not wired.scheduler.check_due()
    clock.advance(minutes=16)
    assert wired.scheduler.check_due()


def test_a_check_that_works_again_clears_the_crash_and_its_error(wired, clock, monkeypatch):
    monkeypatch.setattr(wired.check, "run", lambda: (_ for _ in ()).throw(RuntimeError("db locked")))
    wired.scheduler.run_once()
    monkeypatch.undo()
    wired.source.pages = [page()]
    wired.source.regionals = {}
    clock.advance(minutes=16)
    wired.scheduler.run_once()
    assert wired.scheduler.last_error == "" and wired.scheduler._failed_check_at is None


def test_a_failed_full_check_shows_in_the_header_until_one_succeeds(wired, clock):
    wired.source.pages = SourceError("offline")
    wired.scheduler.run_once()
    assert wired.scheduler.last_error.startswith("Couldn't reach the One Piece site")
    clock.advance(minutes=16)
    wired.source.pages = [page()]
    wired.source.regionals = {}
    wired.scheduler.run_once()
    assert wired.scheduler.last_error == ""


@pytest.mark.regression
def test_the_header_error_survives_the_next_ticks(wired, settings):
    """The loop emptied ``last_error`` at every tick, so a store-search problem vanished within a minute while its
    cause persisted."""
    settings.update(lambda s: setattr(s, "home", HOME))
    checked_once(wired)
    wired.store_source.result = SourceError("TCG+ down")
    wired.scheduler.trigger_stores_check()
    wired.scheduler.run_once()
    assert wired.scheduler.last_error == STORE_DOWN
    ticks, done = [], threading.Event()

    def idle():
        ticks.append(1)
        if len(ticks) == 3:
            done.set()

    wired.scheduler.run_once = idle
    wired.scheduler._tick = 0.01
    thread = threading.Thread(target=wired.scheduler._loop, daemon=True)
    thread.start()
    assert done.wait(5)
    wired.scheduler.stop(timeout=5)
    thread.join(5)
    assert wired.scheduler.last_error == STORE_DOWN


def test_the_store_error_clears_when_the_search_works_again(wired, settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    checked_once(wired)
    wired.store_source.result = SourceError("TCG+ down")
    wired.scheduler.trigger_stores_check()
    wired.scheduler.run_once()
    wired.store_source.returns()
    wired.scheduler.trigger_stores_check()
    wired.scheduler.run_once()
    assert wired.scheduler.last_error == ""


def test_errors_of_different_sources_are_shown_together_and_cleared_one_by_one(wired):
    scheduler = wired.scheduler
    assert scheduler._set_error("stores", "A.") and scheduler._set_error("products", "B.")
    assert scheduler.last_error == "A. B."
    assert scheduler._set_error("stores", "") and scheduler.last_error == "B."
    assert not scheduler._set_error("stores", "")  # nothing changed


def test_a_loop_error_is_cleared_by_the_next_good_iteration(wired):
    calls, done = [], threading.Event()

    def flaky():
        calls.append(1)
        if len(calls) == 1:
            raise RuntimeError("once")
        done.set()

    wired.scheduler.run_once = flaky
    wired.scheduler._tick = 0.01
    thread = threading.Thread(target=wired.scheduler._loop, daemon=True)
    thread.start()
    assert done.wait(5)
    wired.scheduler.stop(timeout=5)
    thread.join(5)
    assert wired.scheduler.last_error == ""


@pytest.mark.regression
def test_concurrent_starts_make_one_lookup_thread(wired, monkeypatch):
    """Checking ``is_alive()`` and starting the thread were two steps without a lock: the main thread and the
    worker could both start one, and two lookups at once break Nominatim's 1 request/s rule."""
    release, started, runs, built = threading.Event(), threading.Event(), [], []

    def hung(stop):
        runs.append(1)
        started.set()
        release.wait(5)
        return False

    monkeypatch.setattr(wired.geocoding, "fill_missing", hung)
    original = wired.scheduler._new_lookup_thread

    def slow_to_build():
        built.append(1)
        thread = original()
        threading.Event().wait(0.05)  # widens the window between the check and the start
        return thread

    monkeypatch.setattr(wired.scheduler, "_new_lookup_thread", slow_to_build)
    gate = threading.Barrier(6)

    def go():
        gate.wait(5)
        wired.scheduler._start_lookups()

    threads = [threading.Thread(target=go) for _ in range(6)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join(5)
    try:
        assert built == [1]  # every start has returned: a second thread would have been built by now
        # the one thread runs the first lookups before the venues: under load it reaches them only later
        assert started.wait(5)
        assert wired.scheduler.wait_for_lookups(0) is False
        assert runs == [1]
    finally:
        release.set()
    assert wired.scheduler.wait_for_lookups(5)


@pytest.mark.regression
def test_a_store_search_problem_during_an_ok_check_shows_in_the_header_until_the_next_check_clears_it(
    wired, clock, settings
):
    """A full check that was ok cleared the check, stores and products errors alike, so a failing TCG+ search
    never showed in the header."""
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.source.pages = [page()]
    wired.source.regionals = {}
    wired.store_source.result = SourceError("TCG+ down")
    wired.scheduler.run_once()
    assert wired.scheduler.last_error == STORE_DOWN
    wired.store_source.returns()
    clock.advance(days=1)
    wired.scheduler.run_once()
    assert wired.scheduler.last_error == ""


def test_a_full_check_reports_each_sources_problem_apart(wired, settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.source.pages = [page()]
    wired.source.regionals = {}
    wired.store_source.result = SourceError("TCG+ down")
    report = wired.check.run()
    assert report.outcome.ok and report.stores_problem == STORE_DOWN and report.products_problem == ""
    assert STORE_DOWN in report.outcome.error


def test_a_failed_site_check_still_shows_the_store_problem_beside_its_own(wired, settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.source.pages = SourceError("site down")
    wired.store_source.result = SourceError("TCG+ down")
    wired.scheduler.run_once()
    assert (
        STORE_DOWN in wired.scheduler.last_error and "Couldn't reach the One Piece site" in wired.scheduler.last_error
    )


def test_an_ok_check_leaves_the_header_clear_of_a_problem_the_search_no_longer_has(wired):
    wired.scheduler._set_error("stores", STORE_DOWN)
    wired.scheduler._set_error("products", "Products: broken.")
    wired.source.pages = [page()]
    wired.source.regionals = {}
    wired.scheduler.run_once()
    assert wired.scheduler.last_error == ""


# ------------------------------------------------------------------ the new-version check


@pytest.fixture
def with_updates(wired, settings, clock, monkeypatch):
    """The scheduler with a new-version check against a feed offering 99.0.0."""
    checker = UpdateChecker(FakeReleaseFeed(), settings, "0.16.1", clock)
    monkeypatch.setattr(wired.scheduler, "_updates", checker)
    return checker


def test_an_iteration_checks_for_a_new_version_when_due_and_tells_the_listeners(wired, with_updates):
    told = []
    wired.scheduler.subscribe(lambda: told.append(with_updates.status.offered))
    checked_once(wired)
    wired.scheduler.run_once()
    assert with_updates.status.offered is not None and told[-1] is not None


def test_the_new_version_check_runs_after_the_event_check(wired, with_updates, monkeypatch):
    order = []
    monkeypatch.setattr(wired.check, "run", lambda: order.append("events") or wired.check.__class__.run(wired.check))
    monkeypatch.setattr(with_updates, "check", lambda: order.append("updates"))
    wired.source.pages, wired.source.regionals = [page()], {}
    wired.scheduler.run_once()
    assert order == ["events", "updates"]


def test_the_new_version_check_waits_a_day(wired, with_updates, clock):
    checked_once(wired)
    wired.scheduler.run_once()
    feed = with_updates._feed
    wired.scheduler.run_once()
    assert feed.calls == 1
    clock.advance(hours=24)
    wired.scheduler.run_once()
    assert feed.calls == 2


def test_with_the_switch_off_no_iteration_asks(wired, with_updates, settings):
    settings.update(lambda s: setattr(s.updates, "check", False))
    checked_once(wired)
    wired.scheduler.run_once()
    assert with_updates._feed.calls == 0


def test_a_failed_new_version_check_leaves_the_event_check_and_the_header_alone(wired, with_updates):
    with_updates._feed.result = ReleaseFeedError("https://api.test: HTTP 403 Forbidden")
    wired.source.pages, wired.source.regionals = [page()], {}
    wired.scheduler.run_once()
    assert wired.scheduler.last_error == "" and with_updates.status.error is not None
    assert wired.board.last_run().outcome.ok


def test_an_unlicensed_app_still_learns_of_new_versions(wired, with_updates, monkeypatch):
    monkeypatch.setattr(wired.scheduler, "_allowed", lambda: False)
    wired.scheduler.run_once()
    assert with_updates.status.offered is not None and wired.board.last_run() is None


@pytest.mark.regression
def test_lookups_asked_for_while_a_round_runs_get_a_round_of_their_own(wired, monkeypatch):
    """A check that ended while the start-up lookups still ran asked for lookups and was ignored: the tournaments
    it had just stored got no place, price or pictures until the next check, a day later."""
    release, started, runs = threading.Event(), threading.Event(), []

    def slow(stop):
        runs.append(1)
        started.set()
        release.wait(5)
        return False

    monkeypatch.setattr(wired.geocoding, "fill_missing", slow)
    wired.scheduler._start_lookups()
    assert started.wait(5)
    wired.scheduler._start_lookups()  # as the check does when it ends: the first round is still running
    wired.scheduler._start_lookups()  # however often it is asked meanwhile, one more round is enough
    release.set()
    assert wired.scheduler.wait_for_lookups(5)
    assert runs == [1, 1]
    wired.scheduler._start_lookups()  # and with none running, a new round starts as before
    assert wired.scheduler.wait_for_lookups(5)
    assert runs == [1, 1, 1]


def test_no_second_round_starts_once_the_scheduler_is_stopping(wired, monkeypatch):
    release, started, runs = threading.Event(), threading.Event(), []

    def slow(stop):
        runs.append(1)
        started.set()
        release.wait(5)
        return False

    monkeypatch.setattr(wired.geocoding, "fill_missing", slow)
    wired.scheduler._start_lookups()
    assert started.wait(5)
    wired.scheduler._start_lookups()
    wired.scheduler._stop.set()
    release.set()
    assert wired.scheduler.wait_for_lookups(5)
    assert runs == [1]


def test_a_lookup_round_that_crashes_outright_does_not_block_the_next(wired, monkeypatch):
    from bounty_board.application import scheduler as scheduler_module

    crashed = []
    monkeypatch.setattr(threading, "excepthook", lambda args: crashed.append(args.exc_type))
    fan_out = scheduler_module.fan_out

    def broken(*args, **kwargs):
        raise RuntimeError("no threads left")

    monkeypatch.setattr(scheduler_module, "fan_out", broken)
    wired.scheduler._start_lookups()
    assert wired.scheduler.wait_for_lookups(5) and crashed == [RuntimeError]
    monkeypatch.setattr(scheduler_module, "fan_out", fan_out)
    first = wired.scheduler._lookup_thread
    wired.scheduler._start_lookups()
    assert wired.scheduler._lookup_thread is not first, "a new round starts: the crashed one isn't still counted"
    assert wired.scheduler.wait_for_lookups(5)
