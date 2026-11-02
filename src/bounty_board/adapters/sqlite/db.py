#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.740753
Revised: 2026/11/02 08:40:58.802027

SQLite engine creation and schema migration.

Migrations run programmatically at start-up, from the ``migrations`` folder
shipped inside the package. A database already at the newest revision is told
apart without Alembic: its version table is compared with the revision ids
read from the migration files, and Alembic (with Mako and its plugins, a few
hundred modules) is only imported when there is something to upgrade. That
import took seconds of a cold start from a spinning disk.

Foreign keys are on for the app (every connection) and off while a migration runs: SQLite can only change a
table's columns by rebuilding it, which breaks references to it for the moment. ``migration_connection`` turns
them off, then checks the references the migration left before committing.
"""

import logging
import re
from collections.abc import Generator
from contextlib import contextmanager
from pathlib import Path

from sqlalchemy import Connection, Engine, create_engine, event, inspect, text
from sqlalchemy.engine import URL

logger = logging.getLogger("bounty_board.adapters.sqlite.db")

MIGRATIONS_DIR = Path(__file__).parent / "migrations"
_REVISION_LINE = re.compile(r"^(down_revision|revision)\b[^=\n]*=\s*(?:None|[\"']([^\"']+)[\"'])", re.MULTILINE)


def make_engine(db_file: Path) -> Engine:
    engine = create_engine(
        URL.create("sqlite", database=str(db_file)), connect_args={"check_same_thread": False, "timeout": 30}
    )

    @event.listens_for(engine, "connect")
    def _sqlite_pragmas(dbapi_connection, _record):
        cursor = dbapi_connection.cursor()
        cursor.execute("PRAGMA foreign_keys=ON")
        cursor.execute("PRAGMA journal_mode=WAL")
        cursor.close()

    return engine


def migrate(engine: Engine) -> None:
    head = head_revisions()
    if head and _stored_revisions(engine) == head:
        logger.info("database schema up to date")
        return
    _upgrade(engine)
    logger.info("database schema upgraded")


def head_revisions() -> set[str]:
    """Revisions no other migration builds on, read from the files; empty when one can't be read (Alembic decides)."""
    revisions: set[str] = set()
    parents: set[str] = set()
    for script in (MIGRATIONS_DIR / "versions").glob("*.py"):
        found = {name: value for name, value in _REVISION_LINE.findall(script.read_text(encoding="utf-8"))}
        if not found.get("revision"):
            logger.warning("no revision id found in migration %s; leaving the check to Alembic", script.name)
            return set()
        revisions.add(found["revision"])
        if found.get("down_revision"):
            parents.add(found["down_revision"])
    return revisions - parents


def _stored_revisions(engine: Engine) -> set[str]:
    """The revisions the database is at; empty for a new database."""
    with engine.connect() as connection:
        if not inspect(connection).has_table("alembic_version"):
            return set()
        return {row[0] for row in connection.execute(text("SELECT version_num FROM alembic_version"))}


class BrokenReferencesError(RuntimeError):
    """A migration left rows pointing at rows that don't exist; it was rolled back."""


@contextmanager
def migration_connection(engine: Engine) -> Generator[Connection]:
    """A connection in one transaction with foreign keys off (see the module's docstring), checked before committing.

    References the migration broke roll it all back; ones broken before it (an older database's own) are logged
    and left alone, so they never stop the app from starting."""
    with engine.connect() as connection:
        connection.exec_driver_sql("PRAGMA foreign_keys=OFF")  # SQLite ignores it inside a transaction
        connection.commit()
        try:
            with connection.begin():
                # sqlite3 itself only opens a transaction at the first INSERT/UPDATE/DELETE, which left a failed
                # migration's table changes in place: opened here, everything it does is rolled back together
                connection.exec_driver_sql("BEGIN")
                before = _broken_references(connection)
                if before:
                    logger.warning("database already had %d broken reference(s) in %s", len(before), _tables(before))
                yield connection
                broken = _broken_references(connection) - before
                if broken:
                    logger.error(
                        "migration left %d broken reference(s) in %s; rolled back", len(broken), _tables(broken)
                    )
                    raise BrokenReferencesError(f"broken references in {', '.join(_tables(broken))}")
        finally:
            connection.exec_driver_sql("PRAGMA foreign_keys=ON")  # the connection goes back to the pool
            connection.commit()


def _broken_references(connection: Connection) -> set[tuple]:
    """``PRAGMA foreign_key_check`` rows: (table, rowid, referred table, foreign key index)."""
    return {tuple(row) for row in connection.exec_driver_sql("PRAGMA foreign_key_check")}


def _tables(rows: set[tuple]) -> list[str]:
    return sorted({row[0] for row in rows})


def _upgrade(engine: Engine) -> None:
    # imported here: only a database that needs upgrading pays for loading Alembic
    from alembic import command  # noqa: PLC0415
    from alembic.config import Config  # noqa: PLC0415

    config = Config()
    config.set_main_option("script_location", str(MIGRATIONS_DIR))
    with migration_connection(engine) as connection:
        config.attributes["connection"] = connection
        command.upgrade(config, "head")
