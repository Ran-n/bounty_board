#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 19:17:08.440261
Revised: 2026/11/21 19:17:24.487270

AutoEntryRules: editing a player's rules and arming the store events they
match, against a fake TCG+ and real SQLite.
"""

import datetime as dt
import json
import logging

import pytest

from bounty_board.application.auto_entries import RULES_QUIET, AutoEntries
from bounty_board.application.auto_entry_rules import RETRY_AFTER, AutoEntryRules
from bounty_board.application.players import Players
from bounty_board.application.ports.settings import tcg_plus_account, tcg_plus_token
from bounty_board.application.ports.site import SourceError
from bounty_board.domain.auto_entry_rules import AutoEntryRule, RuleScope
from bounty_board.domain.store_entries import EntryConditions, Question, QuestionKind, Questionnaire
from tests.fakes import HOME, MADRID, START, store_event

OPENS = START + dt.timedelta(hours=2)
MONDAY = dt.datetime(2026, 10, 5, 19, 0, tzinfo=MADRID)
TOURNAMENT = "[October 2026] OP Store Tournament Event"
EVENTS = (
    store_event(1, store_id=7, starts_at=MONDAY, opens_at=OPENS, series=TOURNAMENT),
    store_event(2, store_id=7, starts_at=MONDAY + dt.timedelta(days=2), opens_at=OPENS, series=TOURNAMENT),
    store_event(3, store_id=8, store_name="Hobby Port", starts_at=MONDAY + dt.timedelta(hours=1), opens_at=OPENS),
    store_event(4, store_id=7, starts_at=MONDAY + dt.timedelta(days=7), opens_at=OPENS, series=TOURNAMENT),
)
HABIT = frozenset({"Store Tournament"})


@pytest.fixture
def setup(wired, uow, clock, settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    settings.update(lambda s: setattr(s.stores, "favourite_stores", [8]))
    wired.store_source.returns(*EVENTS)
    wired.stores.update()
    ran = Players(uow, clock).add().id
    wired.vault.set(tcg_plus_token(ran), "token-1")
    wired.vault.set(tcg_plus_account(ran), json.dumps({"name": "Ran", "id": "bnid-1"}))
    for e in EVENTS:
        wired.tcg_plus.conditions_for[e.id] = EntryConditions(opens_at=OPENS)
    auto = AutoEntries(uow, wired.entries, wired.dispatcher, clock)
    changed = []
    rules = AutoEntryRules(uow, wired.entries, auto.arm, lambda: changed.append(True), settings, clock)
    return wired, auto, rules, ran, changed


def _armed(auto: AutoEntries) -> set[int]:
    return {e.id for e in EVENTS if auto.armed(e.id)}


def _habit(rules: AutoEntryRules, ran: int, days=frozenset({0})) -> AutoEntryRule:
    return rules.save(AutoEntryRule(ran, RuleScope.STORE, 7, days, HABIT))


def test_a_monday_habit_arms_the_monday_events_of_that_store_only(setup):
    wired, auto, rules, ran, _ = setup
    _habit(rules, ran)
    assert rules.apply() == 2
    assert _armed(auto) == {1, 4}  # both Mondays at Dragon Cards; not Wednesday's, not Hobby Port's


def test_a_second_pass_arms_nothing_new_and_asks_tcg_plus_nothing(setup):
    wired, auto, rules, ran, _ = setup
    _habit(rules, ran)
    rules.apply()
    wired.tcg_plus.reads.clear()
    assert rules.apply() == 0 and wired.tcg_plus.reads == []


def test_a_hand_disarm_is_never_rearmed_and_the_next_week_still_is(setup):
    wired, auto, rules, ran, _ = setup
    _habit(rules, ran)
    rules.apply()
    auto.disarm(ran, 1)
    rules.apply()
    assert _armed(auto) == {4}


def test_a_signed_out_player_gets_nothing_and_keeps_the_rules(setup):
    wired, auto, rules, ran, _ = setup
    _habit(rules, ran)
    wired.entries.sign_out(ran)
    assert rules.apply() == 0 and _armed(auto) == set()
    assert len(rules.all()) == 1


def test_an_event_refusing_arming_is_asked_once(setup, caplog):
    caplog.set_level(logging.INFO)
    wired, auto, rules, ran, _ = setup
    asks = Questionnaire((Question(1, QuestionKind.TEXT, "Deck?", True),))
    wired.tcg_plus.conditions_for[1] = EntryConditions(opens_at=OPENS, questionnaire=asks)
    _habit(rules, ran)
    rules.apply()
    wired.tcg_plus.reads.clear()
    rules.apply()
    assert _armed(auto) == {4} and ("conditions", "Ran", 1) not in wired.tcg_plus.reads
    assert caplog.text.count("matches a rule but can't be armed") == 1


def test_tcg_plus_down_is_tried_again_only_later(setup, clock):
    wired, auto, rules, ran, _ = setup
    _habit(rules, ran)
    wired.tcg_plus.down = SourceError("unreachable")
    assert rules.apply() == 0
    wired.tcg_plus.down = None
    assert rules.apply() == 0  # not yet
    clock.advance(seconds=RETRY_AFTER.total_seconds())
    assert rules.apply() == 2


def test_a_clash_keeps_the_more_specific_rule_s_event(setup):
    wired, auto, rules, ran, _ = setup
    _habit(rules, ran)
    rules.save(AutoEntryRule(ran, RuleScope.FAVOURITES, kinds=frozenset({"Store Tournament", "Other"}), position=1))
    rules.apply()
    assert 1 in _armed(auto) and 3 not in _armed(auto)  # Hobby Port's starts an hour after the habit's


def test_an_entered_event_blocks_a_clashing_match(setup):
    wired, auto, rules, ran, _ = setup
    wired.tcg_plus.entries = {"bnid-1": {3}}
    wired.entries.refresh()
    _habit(rules, ran)
    rules.apply()
    assert _armed(auto) == {4}


def test_events_whose_registration_opened_are_left_alone(setup, clock):
    wired, auto, rules, ran, _ = setup
    _habit(rules, ran)
    clock.advance(hours=3)
    assert rules.apply() == 0


def test_a_rule_with_no_type_arms_nothing(setup):
    wired, auto, rules, ran, _ = setup
    rules.add(ran)
    assert rules.apply() == 0


def test_add_habit_makes_a_store_rule_then_ticks_more_days(setup):
    wired, auto, rules, ran, changed = setup
    rules.add_habit(ran, EVENTS[0])
    rules.add_habit(ran, EVENTS[1])
    [rule] = rules.all()
    assert rule.scope is RuleScope.STORE and rule.store_id == 7
    assert rule.weekdays == {0, 2} and rule.kinds == HABIT and changed == [True, True]


def test_editing_tells_the_timer(setup):
    wired, auto, rules, ran, changed = setup
    rule = rules.add(ran)
    assert changed == []  # an empty rule arms nothing
    rules.save(AutoEntryRule(ran, kinds=HABIT, id=rule.id))
    rules.delete(rule.id)
    assert changed == [True, True] and rules.all() == []


def test_the_timer_applies_the_rules_unless_an_opening_is_close(setup, uow, clock):
    wired, auto, rules, ran, _ = setup
    auto.follow_rules(rules.apply)
    _habit(rules, ran)
    auto._apply_rules()
    assert _armed(auto) == {1, 4}
    auto.tick()  # plans the warm-up, an hour and a half away
    rules.save(AutoEntryRule(ran, RuleScope.STORE, 7, frozenset({2}), HABIT, position=1))
    auto.rules_due()
    clock.advance(seconds=(OPENS - clock()).total_seconds() - RULES_QUIET.total_seconds() + 60)
    auto.tick()
    auto._apply_rules()
    assert 2 not in _armed(auto)  # too close to the opening: waits
