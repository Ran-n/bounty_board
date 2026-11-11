#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/11 09:18:59.022150
Revised: 2026/11/11 09:18:59.022150

The scheduler while the app isn't licensed: no check, no alert, no lookup, and everything that waited runs once
it is.
"""

import pytest

from tests.fakes import page

pytestmark = pytest.mark.regression


@pytest.fixture
def gate(wired):
    """``gate[0]`` is whether the app may work; starts locked."""
    allowed = [False]
    wired.scheduler._allowed = lambda: allowed[0]
    return allowed


def test_while_locked_nothing_is_checked_even_when_asked(wired, gate, uow):
    wired.source.pages = [page()]
    wired.scheduler.trigger_check()
    wired.scheduler.run_once()
    with uow() as work:
        assert work.runs.last() is None


def test_while_locked_no_timed_alert_goes_out(wired, gate, monkeypatch):
    sent = []
    monkeypatch.setattr(wired.timed, "due", lambda: sent.append("asked") or [])
    wired.scheduler._force_check = False
    monkeypatch.setattr(wired.scheduler, "check_due", lambda: False)
    wired.scheduler.run_once()
    assert sent == []
    gate[0] = True
    wired.scheduler.run_once()
    assert sent == ["asked"]


def test_while_locked_no_lookup_starts(wired, gate):
    wired.scheduler._start_lookups()
    assert wired.scheduler._lookup_thread is None


def test_a_requested_check_waits_for_the_licence_then_runs(wired, gate, uow):
    wired.source.pages = [page()]
    wired.scheduler.trigger_check()
    wired.scheduler.run_once()
    gate[0] = True
    wired.scheduler.resume()
    assert wired.scheduler._wake.is_set()
    assert wired.scheduler.wait_for_lookups(5)
    assert wired.scheduler._lookup_thread is not None, "the lookups left over start"
    wired.scheduler.run_once()
    with uow() as work:
        assert work.runs.last() is not None


def test_by_default_the_scheduler_may_always_work(wired):
    assert wired.scheduler._allowed() is True
