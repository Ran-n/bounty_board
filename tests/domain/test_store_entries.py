#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.691362
Revised: 2026/10/27 16:16:20.975080

When the app may try to enter a store event on TCG+, and what each outcome means.
"""

import datetime as dt

import pytest

from bounty_board.domain.store_entries import EntryConditions, EntryOutcome, entry_blocker

NOW = dt.datetime(2026, 10, 8, 12, 0, tzinfo=dt.UTC)


def test_an_open_event_with_nothing_special_can_be_tried():
    assert entry_blocker(EntryConditions(opens_at=NOW - dt.timedelta(days=1)), NOW) is None
    assert entry_blocker(EntryConditions(), NOW) is None


@pytest.mark.parametrize(
    ("conditions", "outcome"),
    [
        (EntryConditions(event_cancelled=True), EntryOutcome.EVENT_CANCELLED),
        (EntryConditions(at_store=True), EntryOutcome.AT_STORE),
        (EntryConditions(team=True), EntryOutcome.NEEDS_SITE),
        (EntryConditions(identity_check=True), EntryOutcome.NEEDS_SITE),
        (EntryConditions(questionnaire=True), EntryOutcome.NEEDS_SITE),
        (EntryConditions(opens_at=NOW + dt.timedelta(minutes=1)), EntryOutcome.NOT_OPEN),
        (EntryConditions(appliable=False), EntryOutcome.CLOSED),
    ],
)
def test_each_blocker_says_why(conditions, outcome):
    assert entry_blocker(conditions, NOW).outcome is outcome


def test_a_cancelled_event_wins_over_every_other_reason():
    everything = EntryConditions(
        event_cancelled=True, at_store=True, team=True, appliable=False, opens_at=NOW + dt.timedelta(days=1)
    )
    assert entry_blocker(everything, NOW).outcome is EntryOutcome.EVENT_CANCELLED


def test_the_store_taking_entries_itself_wins_over_site_steps():
    assert entry_blocker(EntryConditions(at_store=True, questionnaire=True), NOW).outcome is EntryOutcome.AT_STORE


def test_not_open_yet_is_told_apart_from_closed():
    later = EntryConditions(appliable=False, opens_at=NOW + dt.timedelta(hours=2))
    assert entry_blocker(later, NOW).outcome is EntryOutcome.NOT_OPEN
    assert entry_blocker(later, NOW + dt.timedelta(hours=3)).outcome is EntryOutcome.CLOSED


def test_the_opening_moment_itself_counts_as_open():
    assert entry_blocker(EntryConditions(opens_at=NOW), NOW) is None


@pytest.mark.parametrize("outcome", list(EntryOutcome))
def test_only_registered_waitlisted_and_already_entered_mean_entered(outcome):
    entered = (EntryOutcome.REGISTERED, EntryOutcome.WAITLISTED, EntryOutcome.ALREADY_ENTERED)
    assert outcome.entered is (outcome in entered)
