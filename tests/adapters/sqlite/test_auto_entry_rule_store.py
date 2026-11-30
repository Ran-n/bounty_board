#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 19:17:08.121010
Revised: 2026/11/21 19:17:24.626383

The automatic entry rule tables on real SQLite: rules round-trip with their
days and types, the store scope's check, cascades from players, stores and
events, hand-disarm skips, and migration 0015 both ways.
"""

import datetime as dt

import pytest
from alembic import command
from alembic.config import Config
from sqlalchemy import inspect, text
from sqlalchemy.exc import IntegrityError

from bounty_board.adapters.sqlite.db import MIGRATIONS_DIR
from bounty_board.domain.auto_entry_rules import AutoEntryRule, RuleScope
from bounty_board.domain.players import Player
from bounty_board.domain.store_events import diff_store_events
from tests.fakes import store_event

T0 = dt.datetime(2026, 11, 21, 9, 0, tzinfo=dt.UTC)


def _seed(uow) -> int:
    with uow() as u:
        diff = diff_store_events(u.store_events.stored(), [store_event(5, store_id=7)], lambda e: False)
        u.store_events.apply_diff(diff, T0)
        return u.players.save(Player(first_name="Alba")).id


def test_a_rule_round_trips_with_its_days_and_types(uow):
    alba = _seed(uow)
    habit = AutoEntryRule(alba, RuleScope.STORE, 7, frozenset({0, 4}), frozenset({"Store Tournament"}))
    with uow() as u:
        saved = u.auto_entry_rules.save(habit)
        u.auto_entry_rules.save(AutoEntryRule(alba, RuleScope.RADIUS, position=1))
    with uow() as u:
        first, second = u.auto_entry_rules.all()
    assert first == AutoEntryRule(
        alba, RuleScope.STORE, 7, frozenset({0, 4}), frozenset({"Store Tournament"}), saved.id
    )
    assert second.scope is RuleScope.RADIUS and second.kinds == frozenset() and second.weekdays == frozenset(range(7))


def test_saving_again_replaces_the_days_and_types(uow):
    alba = _seed(uow)
    with uow() as u:
        rule = u.auto_entry_rules.save(AutoEntryRule(alba, kinds=frozenset({"Pre-release", "Other"})))
    with uow() as u:
        u.auto_entry_rules.save(AutoEntryRule(alba, weekdays=frozenset({6}), kinds=frozenset({"Other"}), id=rule.id))
    with uow() as u:
        [stored] = u.auto_entry_rules.all()
    assert stored.weekdays == {6} and stored.kinds == {"Other"}


def test_saving_a_deleted_rule_says_so(uow):
    alba = _seed(uow)
    with pytest.raises(KeyError), uow() as u:
        u.auto_entry_rules.save(AutoEntryRule(alba, id=404))


def test_the_store_scope_needs_a_store_and_only_it_has_one(uow):
    alba = _seed(uow)
    with pytest.raises(IntegrityError), uow() as u:
        u.auto_entry_rules.save(AutoEntryRule(alba, RuleScope.STORE, None))
    with pytest.raises(IntegrityError), uow() as u:
        u.auto_entry_rules.save(AutoEntryRule(alba, RuleScope.FAVOURITES, 7))


def test_deleting_a_rule_takes_its_days_and_types(uow, engine):
    alba = _seed(uow)
    with uow() as u:
        rule = u.auto_entry_rules.save(AutoEntryRule(alba, kinds=frozenset({"Other"})))
    with uow() as u:
        u.auto_entry_rules.delete(rule.id)
    with engine.connect() as c:
        assert c.execute(text("SELECT COUNT(*) FROM auto_entry_rule_day")).scalar_one() == 0
        assert c.execute(text("SELECT COUNT(*) FROM auto_entry_rule_kind")).scalar_one() == 0


def test_deleting_the_player_or_the_store_deletes_their_rules(uow, engine):
    alba = _seed(uow)
    with uow() as u:
        u.auto_entry_rules.save(AutoEntryRule(alba, RuleScope.STORE, 7))
        bo = u.players.save(Player(first_name="Bo")).id
        u.auto_entry_rules.save(AutoEntryRule(bo))
    with engine.begin() as c:
        c.execute(text("DELETE FROM store WHERE id = 7"))
    with uow() as u:
        assert [r.player_id for r in u.auto_entry_rules.all()] == [bo]
        u.players.delete(bo)
    with uow() as u:
        assert u.auto_entry_rules.all() == []


def test_skips_are_kept_once_and_go_with_the_player_or_the_event(uow, engine):
    alba = _seed(uow)
    with uow() as u:
        u.auto_entry_rules.skip(alba, 5)
        u.auto_entry_rules.skip(alba, 5)
    with uow() as u:
        assert u.auto_entry_rules.skipped() == {(alba, 5)}
    with engine.begin() as c:
        c.execute(text("DELETE FROM store_event WHERE id = 5"))
    with uow() as u:
        assert u.auto_entry_rules.skipped() == set()


def test_migration_0015_comes_off_and_back(uow, engine):
    alba = _seed(uow)
    with uow() as u:
        u.auto_entry_rules.save(AutoEntryRule(alba, kinds=frozenset({"Other"})))
        u.auto_entry_rules.skip(alba, 5)
    config = Config()
    config.set_main_option("script_location", str(MIGRATIONS_DIR))
    with engine.begin() as c:
        config.attributes["connection"] = c
        command.downgrade(config, "0014")
    tables = set(inspect(engine).get_table_names())
    assert not tables & {"auto_entry_rule", "auto_entry_rule_day", "auto_entry_rule_kind", "auto_entry_skip"}
    assert "auto_entry" in tables
    with engine.begin() as c:
        config.attributes["connection"] = c
        command.upgrade(config, "0015")
    with uow() as u:
        assert u.auto_entry_rules.all() == [] and u.auto_entry_rules.skipped() == set()
