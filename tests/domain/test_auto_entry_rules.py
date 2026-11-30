#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 19:17:07.712042
Revised: 2026/11/21 19:17:07.712042

Automatic entry rules: which store events a rule matches (place, weekday in
the store's own time zone, type, including types of seasons not listed yet),
and which of several clashing matches is kept.
"""

import datetime as dt
from zoneinfo import ZoneInfo

import pytest

from bounty_board.domain.auto_entry_rules import (
    ALL_DAYS,
    AutoEntryRule,
    Match,
    RuleScope,
    clashes,
    pick,
    rule_matches,
    specificity,
)
from bounty_board.domain.preferences import StoreEventSettings
from tests.fakes import MADRID, store_event

MONDAY = dt.datetime(2026, 11, 23, 19, 0, tzinfo=MADRID)
TUESDAY = MONDAY + dt.timedelta(days=1)
TOURNAMENT = "[November 2026] OP Store Tournament Event"
CHAMPIONSHIP = "CS26-27 Store Championship October (Season 2) [EU]"
STORES = StoreEventSettings(alert_radius_km=10, favourite_stores=[30])


def _rule(**changes) -> AutoEntryRule:
    base = {"player_id": 1, "scope": RuleScope.STORE, "store_id": 7, "kinds": frozenset({"Store Tournament"})}
    return AutoEntryRule(**(base | changes))


def _event(starts_at=MONDAY, series=TOURNAMENT, store_id=7, event_id=1):
    return store_event(event_id, store_id=store_id, starts_at=starts_at, series=series)


def test_a_store_rule_matches_only_that_store():
    assert rule_matches(_rule(), _event(), STORES, 50.0)
    assert not rule_matches(_rule(), _event(store_id=8), STORES, 1.0)


def test_a_favourites_rule_matches_favourite_stores_at_any_distance():
    rule = _rule(scope=RuleScope.FAVOURITES, store_id=None)
    assert rule_matches(rule, _event(store_id=30), STORES, 400.0)
    assert not rule_matches(rule, _event(store_id=7), STORES, 1.0)


def test_a_radius_rule_uses_the_alert_radius():
    rule = _rule(scope=RuleScope.RADIUS, store_id=None)
    assert rule_matches(rule, _event(), STORES, 9.9)
    assert not rule_matches(rule, _event(), STORES, 10.1)
    assert not rule_matches(rule, _event(), STORES, None)


def test_a_monday_rule_matches_monday_and_not_tuesday():
    rule = _rule(weekdays=frozenset({0}))
    assert rule_matches(rule, _event(MONDAY), STORES, 1.0)
    assert not rule_matches(rule, _event(TUESDAY), STORES, 1.0)


def test_the_weekday_is_the_store_s_own_whatever_the_pc_s_zone(monkeypatch):
    """23:30 on a Monday in Madrid is already Tuesday in Tokyo; the rule still sees a Monday."""
    late = dt.datetime(2026, 11, 23, 23, 30, tzinfo=MADRID)
    assert late.astimezone(ZoneInfo("Asia/Tokyo")).weekday() == 1
    monkeypatch.setenv("TZ", "Asia/Tokyo")
    assert rule_matches(_rule(weekdays=frozenset({0})), _event(late), STORES, 1.0)


def test_the_type_must_be_ticked():
    assert not rule_matches(_rule(kinds=frozenset({"Pre-release"})), _event(), STORES, 1.0)


def test_a_new_season_of_a_type_matches_the_same_rule():
    rule = _rule(kinds=frozenset({"Store Championship"}))
    assert rule_matches(rule, _event(series=CHAMPIONSHIP), STORES, 1.0)
    later = "CS27-28 Store Championship February (Season 3) [EU]"
    assert rule_matches(rule, _event(series=later), STORES, 1.0)


def test_an_unknown_kind_matches_only_with_other_ticked():
    instant = _event(series="Instant Event")
    assert not rule_matches(_rule(kinds=frozenset({"Store Tournament"})), instant, STORES, 1.0)
    assert rule_matches(_rule(kinds=frozenset({"Other"})), instant, STORES, 1.0)


@pytest.mark.parametrize(
    "rule",
    [_rule(weekdays=frozenset()), _rule(kinds=frozenset()), _rule(store_id=None)],
)
def test_a_rule_missing_a_day_a_type_or_its_store_matches_nothing(rule):
    assert not rule.ready and not rule_matches(rule, _event(), STORES, 1.0)


def test_a_new_rule_is_every_day_and_no_type_yet():
    rule = AutoEntryRule(player_id=1)
    assert rule.weekdays == ALL_DAYS and rule.kinds == frozenset() and not rule.ready


def test_clashes_within_two_hours_inclusive():
    e = _event()
    assert clashes(e, [_event(MONDAY + dt.timedelta(hours=1, minutes=59), event_id=2)])
    assert clashes(e, [_event(MONDAY + dt.timedelta(hours=2), event_id=2)])
    assert not clashes(e, [_event(MONDAY + dt.timedelta(hours=2, minutes=1), event_id=2)])
    assert not clashes(e, [e])  # itself


def test_specificity_store_then_favourites_then_radius():
    ranks = [specificity(_rule(scope=s, store_id=7 if s is RuleScope.STORE else None)) for s in RuleScope]
    assert ranks == sorted(ranks) and len(set(ranks)) == 3


def test_pick_keeps_the_more_specific_then_the_earlier_and_skips_clashes():
    habit = _event(MONDAY, event_id=1)
    nearby = _event(MONDAY + dt.timedelta(hours=1), store_id=8, event_id=2)
    later = _event(MONDAY + dt.timedelta(hours=5), store_id=8, event_id=3)
    chosen = pick([Match(nearby, 2), Match(habit, 0), Match(later, 2)], [])
    assert chosen == [habit, later]


def test_pick_leaves_out_what_clashes_with_an_entry_already_taken():
    taken = _event(MONDAY, event_id=9)
    assert pick([Match(_event(MONDAY + dt.timedelta(minutes=30), event_id=1), 0)], [taken]) == []
