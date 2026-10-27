#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 17:00:05.411849
Revised: 2026/10/27 12:11:18.014216

The schema migrations as a whole: upgrade an empty database, downgrade it
to nothing and upgrade again; walk every revision up and down one at a time
with data in it; run them again on a migrated database; the tables match the
models; and the command-line path of ``env.py``.
"""

from pathlib import Path

import pytest
from alembic import command
from alembic.autogenerate import compare_metadata
from alembic.config import Config
from alembic.migration import MigrationContext
from alembic.script import ScriptDirectory
from sqlalchemy import inspect, text

from bounty_board.adapters.sqlite.db import MIGRATIONS_DIR, make_engine, migrate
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
    with engine.begin() as connection:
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
