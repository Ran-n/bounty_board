#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:34:02.923053
Revised: 2026/11/21 18:34:28.327743

The ``auto_entry`` table (players armed for store events) on real SQLite:
order, idempotent arming, cascades, and migration 0014 both ways.
"""

import datetime as dt

import pytest
from alembic import command
from alembic.config import Config
from sqlalchemy import inspect, text
from sqlalchemy.exc import IntegrityError

from bounty_board.adapters.sqlite.db import MIGRATIONS_DIR
from bounty_board.domain.auto_entries import Armed
from bounty_board.domain.players import Player
from bounty_board.domain.store_events import diff_store_events
from tests.fakes import store_event

T0 = dt.datetime(2026, 11, 21, 9, 0, tzinfo=dt.UTC)


def _seed(uow, *events):
    with uow() as u:
        diff = diff_store_events(u.store_events.stored(), list(events), lambda e: False)
        u.store_events.apply_diff(diff, T0)
        return [u.players.save(Player(first_name=n)).id for n in ("Alba", "Lago")]


def test_arms_come_back_in_the_order_armed(uow):
    alba, lago = _seed(uow, store_event(5), store_event(6))
    with uow() as u:
        u.auto_entries.arm(lago, 5, T0 + dt.timedelta(seconds=2))
        u.auto_entries.arm(alba, 5, T0)
        u.auto_entries.arm(alba, 6, T0 + dt.timedelta(seconds=1))
    with uow() as u:
        assert u.auto_entries.armed() == [
            Armed(alba, 5, T0),
            Armed(alba, 6, T0 + dt.timedelta(seconds=1)),
            Armed(lago, 5, T0 + dt.timedelta(seconds=2)),
        ]


def test_arming_again_keeps_the_first_time_and_disarming_twice_is_harmless(uow):
    alba, _ = _seed(uow, store_event(5))
    with uow() as u:
        u.auto_entries.arm(alba, 5, T0)
        u.auto_entries.arm(alba, 5, T0 + dt.timedelta(hours=1))
    with uow() as u:
        assert u.auto_entries.armed() == [Armed(alba, 5, T0)]
        u.auto_entries.disarm(alba, 5)
        u.auto_entries.disarm(alba, 5)
    with uow() as u:
        assert u.auto_entries.armed() == []


def test_deleting_the_player_or_the_event_deletes_the_arm(uow, engine):
    alba, lago = _seed(uow, store_event(5), store_event(6))
    with uow() as u:
        u.auto_entries.arm(alba, 5, T0)
        u.auto_entries.arm(lago, 6, T0)
    with uow() as u:
        u.players.delete(alba)
    with engine.begin() as c:
        c.execute(text("DELETE FROM store_event WHERE id = 6"))
    with uow() as u:
        assert u.auto_entries.armed() == []


def test_an_arm_needs_a_real_player_and_event(uow):
    with pytest.raises(IntegrityError), uow() as u:
        u.auto_entries.arm(404, 404, T0)


def _config() -> Config:
    config = Config()
    config.set_main_option("script_location", str(MIGRATIONS_DIR))
    return config


def test_migration_0014_comes_off_and_back_with_the_other_data_kept(uow, engine):
    alba, _ = _seed(uow, store_event(5))
    with uow() as u:
        u.auto_entries.arm(alba, 5, T0)
    config = _config()
    with engine.begin() as c:
        config.attributes["connection"] = c
        command.downgrade(config, "0013")
    assert "auto_entry" not in inspect(engine).get_table_names()
    with engine.connect() as c:
        assert c.execute(text("SELECT first_name FROM player ORDER BY id")).scalars().all() == ["Alba", "Lago"]
        assert c.execute(text("SELECT id FROM store_event")).scalar_one() == 5
    with engine.begin() as c:
        config.attributes["connection"] = c
        command.upgrade(config, "0014")
    with uow() as u:
        assert u.auto_entries.armed() == []
        u.auto_entries.arm(alba, 5, T0)
    with uow() as u:
        assert u.auto_entries.armed() == [Armed(alba, 5, T0)]
