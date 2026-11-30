#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 17:00:05.411849
Revised: 2026/11/30 12:15:11.191822

The schema migrations as a whole: upgrade an empty database, downgrade it
to nothing and upgrade again; walk every revision up and down one at a time
with data in it; run them again on a migrated database; the tables match the
models; the command-line path of ``env.py``; and an up-to-date database
left alone without loading Alembic.
"""

from pathlib import Path

import pytest
from alembic import command
from alembic.autogenerate import compare_metadata
from alembic.config import Config
from alembic.migration import MigrationContext
from alembic.script import ScriptDirectory
from sqlalchemy import inspect, text

from bounty_board.adapters.sqlite import db
from bounty_board.adapters.sqlite.db import (
    MIGRATIONS_DIR,
    BrokenReferencesError,
    head_revisions,
    make_engine,
    migrate,
    migration_connection,
)
from bounty_board.adapters.sqlite.tables import Base

VENUE = "Porto, Portugal"


def _config(connection=None, db=None) -> Config:
    config = Config()
    config.set_main_option("script_location", str(MIGRATIONS_DIR))
    if connection is not None:
        config.attributes["connection"] = connection
    if db is not None:
        config.cmd_opts = type("Opts", (), {"x": [f"db={db}"]})()
    return config


def _revisions() -> list[str]:
    """Every revision, oldest first."""
    return [s.revision for s in reversed(list(ScriptDirectory.from_config(_config()).walk_revisions()))]


def _step(engine, target: str, down: bool = False) -> None:
    with migration_connection(engine) as connection:
        (command.downgrade if down else command.upgrade)(_config(connection), target)


def _current(engine) -> str | None:
    with engine.connect() as connection:
        return MigrationContext.configure(connection).get_current_revision()


def _tables(engine) -> set[str]:
    return set(inspect(engine).get_table_names()) - {"alembic_version"}


@pytest.fixture
def engine(tmp_path):
    engine = make_engine(tmp_path / "m.db")
    yield engine
    engine.dispose()


def test_up_down_and_up_again(engine):
    migrate(engine)
    assert _current(engine) == _revisions()[-1]
    assert _tables(engine) == set(Base.metadata.tables)
    _step(engine, "base", down=True)
    assert _current(engine) is None and _tables(engine) == set()
    migrate(engine)
    assert _current(engine) == _revisions()[-1] and _tables(engine) == set(Base.metadata.tables)


def test_the_tables_match_the_models(engine):
    """A model changed without a migration (or the other way round) fails here."""
    migrate(engine)
    with engine.connect() as connection:
        drift = compare_metadata(MigrationContext.configure(connection), Base.metadata)
    assert drift == []


def test_every_revision_one_at_a_time_keeps_the_data(engine):
    """Up one revision at a time with a venue stored from the first one on, then down the same way."""
    revisions = _revisions()
    _step(engine, revisions[0])
    with engine.begin() as connection:
        connection.execute(
            text(
                "INSERT INTO venue_location (query, latitude, longitude, looked_up_at) VALUES (:q, 41.15, -8.61, :at)"
            ),
            {"q": VENUE, "at": "2026-10-04 10:00:00"},
        )

    def venue_kept() -> bool:
        with engine.connect() as connection:
            return (
                connection.execute(text("SELECT count(*) FROM venue_location WHERE query = :q"), {"q": VENUE}).scalar()
                == 1
            )

    for revision in revisions[1:]:
        _step(engine, revision)
        assert _current(engine) == revision and venue_kept(), revision
    for revision in reversed(revisions[:-1]):
        _step(engine, revision, down=True)
        assert _current(engine) == revision and venue_kept(), revision


_FILLER = {"INTEGER": 1, "VARCHAR": "x", "TEXT": "x", "BOOLEAN": 0, "FLOAT": 0.5, "DATE": "2026-01-01"}
_FILLER["DATETIME"] = "2026-01-01 00:00:00.000000"


def _one_row_everywhere(engine) -> dict[str, int]:
    """One row in every table, parents first, each reference pointing at its parent's row; returns the counts."""
    with engine.begin() as connection:
        schema = inspect(connection)
        tables = [t for t in schema.get_table_names() if t != "alembic_version"]
        stored: dict[str, dict[str, object]] = {}
        while len(stored) < len(tables):
            for table in tables:
                keys = schema.get_foreign_keys(table)
                if table in stored or any(
                    k["referred_table"] not in stored for k in keys if k["referred_table"] != table
                ):
                    continue
                row = {
                    column: stored[k["referred_table"]][referred]
                    for k in keys
                    if k["referred_table"] != table
                    for column, referred in zip(k["constrained_columns"], k["referred_columns"], strict=True)
                }
                key = schema.get_pk_constraint(table)["constrained_columns"]
                for c in schema.get_columns(table):
                    own_id = key == [c["name"]] and str(c["type"]) == "INTEGER"  # SQLite numbers it
                    if c["name"] not in row and not own_id and not c["nullable"] and c.get("default") is None:
                        row[c["name"]] = _FILLER[str(c["type"]).split("(")[0]]
                names = ", ".join(row)
                values = ", ".join(f":{name}" for name in row)
                result = connection.execute(text(f"INSERT INTO {table} ({names}) VALUES ({values})"), row)
                stored[table] = {**row, "id": result.lastrowid}
        return {t: connection.execute(text(f"SELECT count(*) FROM {t}")).scalar() for t in tables}


CLEARED_ON_PURPOSE = {
    "0002": {"venue_location"},  # venues stored without coordinates are looked up again
    "0003": {"prize_tier", "prize_item"},  # prizes are re-read with their pictures
}
"""Rows a migration deletes by design (see its docstring), by the revision that does it."""


@pytest.mark.regression
@pytest.mark.parametrize("start", _revisions()[:-1])
def test_upgrading_from_any_revision_keeps_every_row(engine, start):
    """SQLite alters a table by re-creating it; with foreign keys on, dropping the old one cascaded into the
    tables pointing at it: upgrades emptied the delivery log (0007, 0010) and who's going (0011, 0012)."""
    revisions = _revisions()
    _step(engine, start)
    before = _one_row_everywhere(engine)
    migrate(engine)
    cleared = set().union(*(CLEARED_ON_PURPOSE.get(r, set()) for r in revisions[revisions.index(start) + 1 :]))
    with engine.connect() as connection:
        after = {t: connection.execute(text(f"SELECT count(*) FROM {t}")).scalar() for t in before}
    assert {t: n for t, n in after.items() if t not in cleared} == {t: n for t, n in before.items() if t not in cleared}


def test_a_migration_leaving_broken_references_is_rolled_back(engine, caplog):
    migrate(engine)
    with (
        caplog.at_level("ERROR", logger="bounty_board.adapters.sqlite.db"),
        pytest.raises(BrokenReferencesError, match="delivery"),
        migration_connection(engine) as connection,
    ):
        connection.execute(
            text(
                "INSERT INTO delivery (notification_id, channel, ok, error, attempted_at) "
                "VALUES (999, 'email', 1, '', '2026-01-01 00:00:00')"
            )
        )
    assert "broken reference(s) in ['delivery']" in caplog.text
    with engine.connect() as connection:
        assert connection.execute(text("SELECT count(*) FROM delivery")).scalar() == 0


def test_foreign_keys_are_back_on_after_a_migration(engine):
    migrate(engine)
    with engine.connect() as connection:
        assert connection.exec_driver_sql("PRAGMA foreign_keys").scalar() == 1


def test_migrating_a_migrated_database_changes_nothing(engine):
    migrate(engine)
    with engine.begin() as connection:
        connection.execute(
            text("INSERT INTO venue_location (query, latitude, longitude, looked_up_at) VALUES (:q, 1, 2, :at)"),
            {"q": VENUE, "at": "2026-10-04 10:00:00"},
        )
    migrate(engine)
    with engine.connect() as connection:
        assert connection.execute(text("SELECT count(*) FROM venue_location")).scalar() == 1
    assert _current(engine) == _revisions()[-1]


def test_the_command_line_names_the_database_file(tmp_path):
    db = tmp_path / "cli.db"
    command.upgrade(_config(db=db), "head")
    engine = make_engine(db)
    try:
        assert _current(engine) == _revisions()[-1]
    finally:
        engine.dispose()


@pytest.mark.regression
def test_the_repository_alembic_ini_finds_the_migrations():
    """``alembic.ini`` used to point at a ``storage/migrations`` folder that no longer exists."""
    config = Config(str(Path(__file__).parents[3] / "alembic.ini"))
    assert Path(config.get_main_option("script_location")).resolve() == MIGRATIONS_DIR.resolve()
    assert ScriptDirectory.from_config(config).get_current_head() == _revisions()[-1]


def test_the_command_line_without_a_database_file_says_how(tmp_path):
    with pytest.raises(SystemExit, match="pass the database file"):
        command.upgrade(_config(), "head")


def test_offline_migrations_are_refused():
    with pytest.raises(SystemExit, match="offline migrations are not supported"):
        command.upgrade(_config(), "head", sql=True)


def test_the_heads_read_from_the_files_are_alembics():
    assert head_revisions() == set(ScriptDirectory.from_config(_config()).get_heads())


@pytest.mark.regression
def test_an_up_to_date_database_is_left_without_loading_alembic(engine, monkeypatch, caplog):
    """Loading Alembic on every start took seconds of a cold start from a spinning disk."""
    migrate(engine)
    monkeypatch.setattr(db, "_upgrade", lambda _engine: pytest.fail("Alembic ran on an up-to-date database"))
    with caplog.at_level("INFO", logger="bounty_board.adapters.sqlite.db"):
        migrate(engine)
    assert "database schema up to date" in caplog.text


def test_a_database_behind_is_upgraded(engine, caplog):
    revisions = _revisions()
    _step(engine, revisions[-2])
    with caplog.at_level("INFO", logger="bounty_board.adapters.sqlite.db"):
        migrate(engine)
    assert _current(engine) == revisions[-1] and "database schema upgraded" in caplog.text


def test_a_migration_without_a_readable_id_leaves_the_check_to_alembic(engine, tmp_path, monkeypatch, caplog):
    versions = tmp_path / "migrations" / "versions"
    versions.mkdir(parents=True)
    (versions / "0001_odd.py").write_text("revision = make_id()\n", encoding="utf-8")
    monkeypatch.setattr(db, "MIGRATIONS_DIR", tmp_path / "migrations")
    upgrades = []
    monkeypatch.setattr(db, "_upgrade", upgrades.append)
    with caplog.at_level("WARNING", logger="bounty_board.adapters.sqlite.db"):
        assert head_revisions() == set()
        migrate(engine)
    assert upgrades == [engine] and "0001_odd.py" in caplog.text


def test_the_notification_log_is_indexed_by_page(engine):
    """Searched by page (first-run reminders) and cleared when a page is deleted: a full scan without it."""
    migrate(engine)
    indexes = {tuple(i["column_names"]) for i in inspect(engine).get_indexes("notification")}
    assert ("page_url",) in indexes


def test_downgrading_the_player_phone_country_restores_the_dialling_code(engine):
    """0005 swapped the stored dialling code for the country: going back writes the country's code again."""
    _step(engine, "0005")
    _one_row_everywhere(engine)
    with engine.begin() as connection:
        connection.execute(text("UPDATE player SET phone_country = 'ES'"))
    _step(engine, "0004", down=True)
    with engine.connect() as connection:
        assert connection.execute(text("SELECT phone_country_code FROM player")).scalar() == "+34"


_ORPHAN = (
    "INSERT INTO delivery (notification_id, channel, ok, error, attempted_at) "
    "VALUES (999, 'email', 1, '', '2026-01-01 00:00:00')"
)


@pytest.mark.regression
def test_a_failed_migrations_table_changes_are_rolled_back_too(engine):
    """sqlite3 only opened the transaction at the first data change: a failed migration's new table stayed."""
    migrate(engine)
    with pytest.raises(BrokenReferencesError), migration_connection(engine) as connection:
        connection.exec_driver_sql("CREATE TABLE scratch (id INTEGER PRIMARY KEY)")
        connection.exec_driver_sql(_ORPHAN)
    assert not inspect(engine).has_table("scratch")


def test_references_broken_before_a_migration_are_logged_not_fatal(engine, caplog):
    migrate(engine)
    with engine.connect() as connection:
        connection.exec_driver_sql("PRAGMA foreign_keys=OFF")
        connection.exec_driver_sql(_ORPHAN)
        connection.commit()
        connection.exec_driver_sql("PRAGMA foreign_keys=ON")
    with caplog.at_level("WARNING", logger="bounty_board.adapters.sqlite.db"), migration_connection(engine) as conn:
        conn.exec_driver_sql("CREATE INDEX ix_scratch ON delivery (channel)")
    assert "database already had 1 broken reference(s) in ['delivery']" in caplog.text
    assert "ix_scratch" in {i["name"] for i in inspect(engine).get_indexes("delivery")}


@pytest.mark.regression
def test_a_database_a_newer_version_upgraded_is_refused_untouched(engine, monkeypatch):
    """0.18.0 met a database 0.19.0 had taken to 0015 and died inside Alembic: "Can't locate revision '0015'"."""
    migrate(engine)
    with engine.begin() as connection:
        connection.execute(text("UPDATE alembic_version SET version_num = '9999'"))
    monkeypatch.setattr(db, "_upgrade", lambda _engine: pytest.fail("Alembic ran on a newer database"))
    with pytest.raises(db.DatabaseTooNewError) as refused:
        migrate(engine)
    assert refused.value.unknown == {"9999"} and _current(engine) == "9999"
