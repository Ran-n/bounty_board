#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:21.531160
Revised: 2026/11/02 08:41:12.718597

SQLite adapter: engine URL, store event time zones, and migration 0005 standing on its own.
"""

import datetime as dt
import logging

import pytest
from hypothesis import given, settings
from hypothesis import strategies as st
from sqlalchemy import text

from bounty_board.adapters.sqlite import db
from bounty_board.adapters.sqlite.db import make_engine, migrate
from bounty_board.adapters.sqlite.repositories import store_events
from bounty_board.adapters.sqlite.repositories.store_events import _zone, _zone_name
from bounty_board.adapters.sqlite.unit_of_work import SqlUnitOfWorkFactory
from bounty_board.domain.store_events import diff_store_events
from tests.adapters.sqlite.test_migrations import MIGRATIONS_DIR, _one_row_everywhere, _step
from tests.fakes import store_event

T0 = dt.datetime(2026, 10, 1, 12, tzinfo=dt.UTC)


# ---------------------------------------------------------------- engine URL


@pytest.mark.parametrize("name", ["plain.db", "with space.db", "100%.db", "a#b&c=d.db", "ñandú.db"])
def test_the_engine_opens_a_file_whose_name_has_url_characters(tmp_path, name):
    """The URL used to be an f-string, ``sqlite:///{path}``, where a ``?`` in the path (not possible on Windows, so
    not tested here) would have been read as a query; ``URL.create`` passes the path through as it is."""
    folder = tmp_path / name.replace(".db", "")
    folder.mkdir()
    file = folder / name
    engine = make_engine(file)
    try:
        migrate(engine)
    finally:
        engine.dispose()
    assert file.is_file() and file.stat().st_size > 0
    assert sorted(p.name for p in folder.iterdir() if not p.name.endswith(("-wal", "-shm"))) == [name]


def test_the_engine_url_names_the_file_as_given(tmp_path):
    engine = make_engine(tmp_path / "x.db")
    try:
        assert engine.url.database == str(tmp_path / "x.db") and engine.url.drivername == "sqlite"
    finally:
        engine.dispose()


def test_the_module_docstring_says_why_foreign_keys_go_off():
    """``migration_connection`` points readers at the module's docstring for it."""
    assert "Foreign keys" in db.__doc__ and "migration" in db.__doc__


# ---------------------------------------------------------------- store event time zones


@pytest.fixture
def uow(tmp_path):
    engine = make_engine(tmp_path / "z.db")
    migrate(engine)
    yield SqlUnitOfWorkFactory(engine)
    engine.dispose()


def _store(uow, event):
    with uow() as u:
        u.store_events.apply_diff(diff_store_events(u.store_events.stored(), [event], lambda _: False), T0)


def _stored(uow, event_id=101):
    with uow() as u:
        return u.store_events.stored()[event_id].event


def _offset(hours, minutes=0):
    return dt.timezone(dt.timedelta(hours=hours, minutes=minutes))


@pytest.mark.regression
@pytest.mark.parametrize("zone", [_offset(2), _offset(-7), _offset(5, 30), _offset(-3, -30), _offset(13)])
def test_a_fixed_offset_store_event_keeps_its_clock(uow, zone):
    """Any ``tzinfo`` that wasn't a ``ZoneInfo`` was stored as "UTC": the instant survived, but the store's wall
    time shown to the user became UTC."""
    event = store_event(starts_at=dt.datetime(2026, 10, 10, 17, 0, tzinfo=zone))
    _store(uow, event)
    got = _stored(uow)
    assert got.starts_at == event.starts_at
    assert got.starts_at.utcoffset() == event.starts_at.utcoffset()
    assert got.starts_at.hour == 17 and got == event


def test_utc_store_event_round_trips(uow):
    event = store_event(starts_at=dt.datetime(2026, 10, 10, 17, 0, tzinfo=dt.UTC))
    _store(uow, event)
    assert _stored(uow) == event and _stored(uow).starts_at.utcoffset() == dt.timedelta(0)


def test_an_iana_zone_still_round_trips(uow):
    event = store_event()
    _store(uow, event)
    assert _stored(uow).starts_at.tzinfo.key == "Europe/Madrid"


def test_a_naive_time_is_stored_as_utc_with_a_warning(caplog):
    with caplog.at_level(logging.WARNING, store_events.logger.name):
        assert _zone_name(dt.datetime(2026, 10, 10, 17, 0)) == "UTC"
    assert [r.levelno for r in caplog.records] == [logging.WARNING]


@pytest.mark.parametrize(
    ("zone", "name"),
    [(_offset(0), "UTC"), (_offset(2), "+02:00"), (_offset(-7), "-07:00"), (_offset(5, 30), "+05:30")],
)
def test_zone_names_for_fixed_offsets(zone, name):
    assert _zone_name(dt.datetime(2026, 1, 1, tzinfo=zone)) == name


@given(st.integers(min_value=-23 * 60 - 59, max_value=23 * 60 + 59))
@settings(max_examples=300)
def test_every_whole_minute_offset_round_trips_through_its_name(minutes):
    zone = dt.timezone(dt.timedelta(minutes=minutes))
    moment = dt.datetime(2026, 6, 1, 9, 30, tzinfo=zone)
    back = _zone(_zone_name(moment))
    assert moment.astimezone(back).utcoffset() == moment.utcoffset()


def test_an_unknown_zone_name_is_still_an_error_not_utc():
    with pytest.raises(Exception, match="Nowhere"):
        _zone("Mars/Nowhere")


# ---------------------------------------------------------------- migration 0005


def _fresh(tmp_path):
    return make_engine(tmp_path / "m.db")


@pytest.mark.regression
def test_migration_0005_does_not_import_the_app():
    """It imported ``domain.phone_countries``: editing that list (a new country, a renamed one) silently changed
    what upgrading an old database did. The mapping it needs is frozen inside it."""
    source = (MIGRATIONS_DIR / "versions" / "0005_player_phone_country.py").read_text(encoding="utf-8")
    assert "bounty_board" not in source and "PHONE_COUNTRIES" not in source and "COUNTRY_DIALS" in source


@pytest.mark.parametrize(
    ("code", "country"),
    [("+34", "ES"), ("34", "ES"), (" +351 ", "PT"), ("+1", "US"), ("+44", "GB"), ("+7", "RU"), ("+39", "IT"),
     ("", ""), ("abc", ""), ("+999999", "")],
)  # fmt: skip
def test_upgrading_0005_turns_a_dialling_code_into_its_country(tmp_path, code, country):
    engine = _fresh(tmp_path)
    try:
        _step(engine, "0004")
        _one_row_everywhere(engine)
        with engine.begin() as connection:
            connection.execute(text("UPDATE player SET phone_country_code = :c"), {"c": code})
        _step(engine, "0005")
        with engine.connect() as connection:
            assert connection.execute(text("SELECT phone_country FROM player")).scalar() == country
    finally:
        engine.dispose()


def test_the_frozen_mapping_has_every_main_country_for_shared_codes():
    from importlib import util

    spec = util.spec_from_file_location("m0005", MIGRATIONS_DIR / "versions" / "0005_player_phone_country.py")
    module = util.module_from_spec(spec)
    spec.loader.exec_module(module)
    countries = dict(module.COUNTRY_DIALS)
    assert len(countries) == len(module.COUNTRY_DIALS) > 200
    assert all(countries[country] == dial for dial, country in module.MAIN_COUNTRY.items())
