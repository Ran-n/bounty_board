#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.448878
Revised: 2026/11/01 17:05:14.039588

Alembic environment.

The app passes its own connection through ``config.attributes["connection"]``
(see adapters/sqlite/db.py). From the command line, name the database file:
``uv run alembic -x db=path/to/bounty_board.db revision --autogenerate -m "..."``.
"""

from pathlib import Path

from alembic import context

from bounty_board.adapters.sqlite.db import make_engine, migration_connection
from bounty_board.adapters.sqlite.tables import Base

config = context.config
target_metadata = Base.metadata


def run_migrations_online() -> None:
    connection = config.attributes.get("connection")
    if connection is not None:
        _run(connection)
        return
    db_file = context.get_x_argument(as_dictionary=True).get("db")
    if not db_file:
        raise SystemExit("pass the database file: alembic -x db=path/to/bounty_board.db ...")
    engine = make_engine(Path(db_file))
    try:
        with migration_connection(engine) as own_connection:
            _run(own_connection)
    finally:
        engine.dispose()


def _run(connection) -> None:
    context.configure(connection=connection, target_metadata=target_metadata, render_as_batch=True)
    with context.begin_transaction():
        context.run_migrations()


if context.is_offline_mode():
    raise SystemExit("offline migrations are not supported")
run_migrations_online()
