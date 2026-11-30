#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:34:00.728720
Revised: 2026/11/21 18:34:27.645524

AutoEntries: arming players for a store event (kept in the database, refused
for events the app couldn't enter them in at the opening) and the timer's
thread starting and stopping.
"""

import datetime as dt
import threading

import pytest

from bounty_board.application.auto_entries import THREAD, AutoEntries
from bounty_board.domain.store_entries import EntryConditions, EntryOutcome, EntryResult
from tests.application.auto_entry_world import ASKS, EVENT, OPENS, START

# ---------------------------------------------------------------- arming


def test_arming_is_kept_in_the_database_and_shown_at_once(world, uow):
    assert world.auto.arm(world.ran, EVENT) is None
    assert world.auto.armed(EVENT) == {world.ran}
    again = AutoEntries(uow, world.wired.entries, world.wired.dispatcher, world.clock)  # the app restarted
    assert again.armed(EVENT) == {world.ran}
    world.auto.disarm(world.ran, EVENT)
    assert world.auto.armed(EVENT) == frozenset()
    assert AutoEntries(uow, world.wired.entries, world.wired.dispatcher, world.clock).armed(EVENT) == frozenset()


def test_arming_reads_the_conditions_but_sends_nothing(world):
    world.auto.arm(world.ran, EVENT)
    assert world.wired.tcg_plus.reads == [("conditions", "Ran", EVENT)] and world.posts() == []


def test_an_event_asking_questions_is_not_armed(world):
    world.wired.tcg_plus.conditions_for[EVENT] = EntryConditions(opens_at=OPENS, questionnaire=ASKS)
    assert world.auto.arm(world.ran, EVENT) == EntryResult(EntryOutcome.ARM_NEEDS_ANSWERS)
    assert world.auto.armed(EVENT) == frozenset()


@pytest.mark.parametrize(
    ("conditions", "outcome"),
    [
        (EntryConditions(opens_at=OPENS, at_store=True), EntryOutcome.AT_STORE),
        (EntryConditions(opens_at=OPENS, event_cancelled=True), EntryOutcome.EVENT_CANCELLED),
        (EntryConditions(opens_at=OPENS, team=True), EntryOutcome.NEEDS_SITE),
    ],
)
def test_an_event_the_app_could_not_enter_is_refused_when_arming(world, conditions, outcome):
    world.wired.tcg_plus.conditions_for[EVENT] = conditions
    assert world.auto.arm(world.ran, EVENT) == EntryResult(outcome)
    assert world.auto.armed(EVENT) == frozenset()


def test_arming_once_registration_opened_enters_at_once(world):
    world.wired.tcg_plus.conditions_for[EVENT] = EntryConditions(opens_at=START - dt.timedelta(minutes=1))
    assert world.auto.arm(world.ran, EVENT) == EntryResult(EntryOutcome.REGISTERED)
    assert world.posts() == ["Ran"] and world.auto.armed(EVENT) == frozenset()


def test_arming_twice_keeps_the_first_place_in_the_order(world, uow):
    world.auto.arm(world.ran, EVENT)
    first = world.clock()
    world.clock.advance(seconds=30)
    world.auto.arm(world.ran, EVENT)
    with uow() as u:
        [armed] = u.auto_entries.armed()
    assert armed.armed_at == first


# ---------------------------------------------------------------- the thread


def test_the_thread_starts_and_stops_within_the_timeout(world):
    world.auto.start()
    try:
        assert any(t.name == THREAD for t in threading.enumerate())
    finally:
        world.auto.stop(timeout=5)
    assert not any(t.name == THREAD and t.is_alive() for t in threading.enumerate())


def test_a_bug_in_one_pass_does_not_end_the_thread(world, monkeypatch, caplog):
    calls = []
    real = world.auto._timer.tick

    def failing():
        calls.append(1)
        if len(calls) == 1:
            raise RuntimeError("boom")
        return real()

    monkeypatch.setattr(world.auto._timer, "tick", failing)
    monkeypatch.setattr("bounty_board.application.auto_entries.MAX_SLEEP", dt.timedelta(milliseconds=10))
    world.auto.start()
    try:
        deadline = threading.Event()
        for _ in range(200):
            if len(calls) >= 2:
                break
            deadline.wait(0.01)
    finally:
        world.auto.stop(timeout=5)
    assert len(calls) >= 2 and "an automatic entry pass failed" in caplog.text
