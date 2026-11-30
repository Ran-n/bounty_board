#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:34:01.222210
Revised: 2026/11/21 18:34:27.818371

The automatic entries' timer, one pass at a time (``tick``) against a fake
TCG+ and a fake clock: warm-up, firing by TCG+'s clock, retries, the result
alert, late and dropped arms, the licence lock.
"""

import datetime as dt

from bounty_board.application.ports.site import SourceError
from bounty_board.domain.auto_entries import FIRE_TRIES, MAX_SLEEP, WARM_UP
from bounty_board.domain.store_entries import EntryConditions, EntryOutcome, EntryResult
from tests.application.auto_entry_world import ASKS, EVENT, NOT_OPEN, OPENS, armed_both, at, store_event

# ---------------------------------------------------------------- the timer


def test_nothing_happens_before_the_warm_up(world):
    world.auto.arm(world.ran, EVENT)
    world.wired.tcg_plus.reads.clear()
    assert world.auto.tick() == world.clock() + MAX_SLEEP  # it looks at the clock again at least every 30 s
    at(world, OPENS - WARM_UP - dt.timedelta(seconds=10))
    assert world.auto.tick() == OPENS - WARM_UP
    assert world.wired.tcg_plus.reads == [] and world.posts() == []


def test_the_warm_up_reads_every_armed_player_and_times_the_entry_by_tcg_plus_clock(world):
    armed_both(world)
    world.wired.tcg_plus.reads.clear()
    at(world, OPENS - WARM_UP)
    received = world.clock()
    world.wired.tcg_plus.clock = (received + dt.timedelta(seconds=2), received)  # TCG+ runs 2 s ahead
    world.auto.tick()
    assert world.wired.tcg_plus.reads == [("conditions", "Ran", EVENT), ("conditions", "Ana", EVENT)]
    fire = OPENS - dt.timedelta(seconds=2.5)  # 2 s by the header, plus half its whole second
    at(world, fire - dt.timedelta(seconds=5))
    assert world.auto.tick() == fire and world.posts() == []
    at(world, fire)
    world.auto.tick()
    assert world.posts() == ["Ran", "Ana"]  # in the order armed, one after the other


def test_without_a_clock_from_tcg_plus_it_fires_by_the_pc_clock(world, caplog):
    world.auto.arm(world.ran, EVENT)
    at(world, OPENS - WARM_UP)
    world.auto.tick()
    at(world, OPENS - dt.timedelta(seconds=5))
    assert world.auto.tick() == OPENS
    assert "TCG+ gave no clock" in caplog.text


def test_entered_at_the_opening_sends_one_alert_and_marks_them(world):
    armed_both(world)
    at(world, OPENS - WARM_UP)
    world.auto.tick()
    at(world, OPENS)
    world.auto.tick()
    assert world.posts() == ["Ran", "Ana"]
    assert world.wired.entries.entered(world.ran, EVENT) is True and world.auto.armed(EVENT) == frozenset()
    [record] = world.records()
    assert "AUTO-ENTRY" in record.title and "Alba: entered." in record.body and "Lago: entered." in record.body
    assert "Late" not in record.body
    world.auto.tick()
    assert world.posts() == ["Ran", "Ana"] and len(world.records()) == 1  # nothing armed any more


def test_the_firing_sends_no_other_tcg_plus_call(world):
    world.auto.arm(world.ran, EVENT)
    at(world, OPENS - WARM_UP)
    world.auto.tick()
    world.wired.tcg_plus.reads.clear()
    at(world, OPENS)
    world.auto.tick()
    assert world.wired.tcg_plus.reads == [] and world.posts() == ["Ran"]


def test_too_early_is_tried_again_a_second_later(world):
    world.auto.arm(world.ran, EVENT)
    at(world, OPENS - WARM_UP)
    world.auto.tick()
    world.wired.tcg_plus.answers = [NOT_OPEN, NOT_OPEN]
    at(world, OPENS)
    world.auto.tick()
    assert world.posts() == ["Ran"] * 3 and world.slept == [1.0, 1.0]
    [record] = world.records()
    assert "Alba: entered." in record.body


def test_closed_just_after_the_opening_counts_as_too_early(world):
    world.auto.arm(world.ran, EVENT)
    at(world, OPENS - WARM_UP)
    world.auto.tick()
    world.wired.tcg_plus.answers = [EntryResult(EntryOutcome.CLOSED)]
    at(world, OPENS)
    world.auto.tick()
    assert world.posts() == ["Ran"] * 2


def test_never_more_than_five_entry_calls_per_player(world):
    armed_both(world)
    at(world, OPENS - WARM_UP)
    world.auto.tick()
    world.wired.tcg_plus.answer = NOT_OPEN
    at(world, OPENS)
    world.auto.tick()
    assert world.posts().count("Ran") == FIRE_TRIES and world.posts().count("Ana") == FIRE_TRIES
    assert world.posts()[:2] == ["Ran", "Ana"]  # each round goes through the players in order
    [record] = world.records()
    assert "hasn't opened yet" in record.body and world.auto.armed(EVENT) == frozenset()


def test_one_player_failing_does_not_stop_the_next(world):
    armed_both(world)
    at(world, OPENS - WARM_UP)
    world.auto.tick()
    world.wired.tcg_plus.valid.discard("token-1")  # Ran's session ends between the warm-up and the opening
    at(world, OPENS)
    world.auto.tick()
    assert world.posts() == ["Ana"]
    [record] = world.records()
    assert "signed Alba out" in record.body and "Lago: entered." in record.body


def test_tcg_plus_down_at_the_opening_is_reported(world):
    world.auto.arm(world.ran, EVENT)
    at(world, OPENS - WARM_UP)
    world.auto.tick()
    world.wired.tcg_plus.down = SourceError("unreachable")
    at(world, OPENS)
    world.auto.tick()
    [record] = world.records()
    assert "Alba" not in record.body.splitlines()[-1] and "TCG+" in record.body.splitlines()[-1]
    assert world.posts() == [] and world.auto.armed(EVENT) == frozenset()


def test_a_questionnaire_appearing_before_the_opening_drops_the_arm(world):
    world.auto.arm(world.ran, EVENT)
    world.wired.tcg_plus.conditions_for[EVENT] = EntryConditions(opens_at=OPENS, questionnaire=ASKS)
    at(world, OPENS - WARM_UP)
    world.auto.tick()
    assert world.auto.armed(EVENT) == frozenset()
    [record] = world.records()
    assert "by hand" in record.body
    at(world, OPENS)
    world.auto.tick()
    assert world.posts() == []


def test_signed_out_at_the_warm_up_drops_the_arm(world):
    world.auto.arm(world.ran, EVENT)
    world.wired.entries.sign_out(world.ran)
    at(world, OPENS - WARM_UP)
    world.auto.tick()
    [record] = world.records()
    assert "Alba: not entered, they aren't signed in to TCG+." in record.body


def test_an_opening_moved_by_tcg_plus_moves_the_firing(world):
    world.auto.arm(world.ran, EVENT)
    later = OPENS + dt.timedelta(minutes=10)
    world.wired.tcg_plus.conditions_for[EVENT] = EntryConditions(opens_at=later)
    at(world, OPENS - WARM_UP)
    world.auto.tick()
    at(world, OPENS)
    world.auto.tick()
    assert world.posts() == []
    at(world, later - dt.timedelta(seconds=5))
    assert world.auto.tick() == later
    at(world, later)
    world.auto.tick()
    assert world.posts() == ["Ran"]


def test_a_missed_opening_fires_once_late(world):
    world.auto.arm(world.ran, EVENT)
    world.wired.tcg_plus.answer = NOT_OPEN
    at(world, OPENS + dt.timedelta(hours=3))  # the app was closed at the opening
    world.auto.tick()
    assert world.posts() == ["Ran"] and world.slept == []
    [record] = world.records()
    assert "Late: the app wasn't running" in record.body


def test_an_opening_missed_by_over_a_day_is_dropped(world):
    world.auto.arm(world.ran, EVENT)
    at(world, OPENS + dt.timedelta(hours=25))
    world.auto.tick()
    assert world.posts() == [] and world.auto.armed(EVENT) == frozenset()
    [record] = world.records()
    assert "over a day ago" in record.body


def test_a_cancelled_event_drops_the_arm(world):
    world.auto.arm(world.ran, EVENT)
    world.wired.store_source.returns(store_event(EVENT, opens_at=OPENS, cancelled=True))
    world.wired.stores.update()
    world.auto.tick()
    [record] = world.records()
    assert "the store cancelled the event" in record.body and world.posts() == []


def test_while_unlicensed_nothing_fires_and_the_arm_waits(world):
    world.auto.arm(world.ran, EVENT)
    world.allowed[0] = False
    at(world, OPENS)
    world.auto.tick()
    assert world.posts() == [] and world.auto.armed(EVENT) == {world.ran}
    world.allowed[0] = True
    world.auto.tick()
    assert world.posts() == ["Ran"]
    [record] = world.records()
    assert "Late" in record.body


def test_an_entry_tcg_plus_already_lists_is_disarmed_without_a_call(world):
    world.auto.arm(world.ran, EVENT)
    world.wired.tcg_plus.entries = {"bnid-1": {EVENT}}
    world.wired.entries.refresh()
    at(world, OPENS)
    world.auto.tick()
    assert world.posts() == [] and world.auto.armed(EVENT) == frozenset() and world.records() == []


def test_listeners_hear_when_arms_fire(world):
    heard = []
    world.auto.subscribe(lambda: heard.append(True))
    world.auto.arm(world.ran, EVENT)
    world.auto.tick()
    assert heard == []
    at(world, OPENS)
    world.auto.tick()
    assert heard == [True]


def test_a_failing_alert_still_removes_the_arm(world, monkeypatch, caplog):
    world.auto.arm(world.ran, EVENT)
    monkeypatch.setattr(world.wired.dispatcher, "dispatch", lambda alerts: 1 / 0)
    at(world, OPENS)
    world.auto.tick()
    assert world.auto.armed(EVENT) == frozenset() and "sending the automatic entry alert" in caplog.text
