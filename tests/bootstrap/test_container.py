#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 17:00:05.228500
Revised: 2026/11/02 08:41:08.765196

The composition root: ``build`` wires a working app on a fresh data folder
(migrated database, settings file, the real adapters) without going online,
and ``close`` stops the background work and releases every resource, safely
more than once; and a start on an up-to-date database loads no library it
doesn't use.
"""

import logging
import os
import subprocess
import sys

import pytest
from sqlalchemy import inspect

from bounty_board.adapters import http_retry
from bounty_board.adapters.page_window import READ_PAGE_FLAG, PageWindowError
from bounty_board.adapters.sqlite.tables import Base
from bounty_board.bootstrap import container, paths
from bounty_board.bootstrap.logging_setup import ROOT_LOGGER


@pytest.fixture(autouse=True)
def retries_allowed():
    """``close`` stops the read retries for the whole process: no test may leave them stopped for the others."""
    http_retry.resume_retries()
    yield
    http_retry.resume_retries()


@pytest.fixture
def built(tmp_path, monkeypatch):
    level = logging.getLogger(ROOT_LOGGER).level
    monkeypatch.setattr(container, "system_locale_tag", lambda: "en_GB")
    result = container.build(tmp_path, tmp_path / "bounty_board.db", tmp_path / "settings.json")
    yield result
    result.close()
    logging.getLogger(ROOT_LOGGER).setLevel(level)


def test_build_migrates_the_database_and_wires_every_service(built, tmp_path):
    assert set(Base.metadata.tables) <= set(inspect(built.engine).get_table_names())
    s = built.services
    assert s.data_dir == tmp_path
    assert s.board.store_events() == [] and s.board.notifications() == []
    assert not s.scheduler.checking and s.store_pages.last_read(1) is None
    assert not (tmp_path / "settings.json").exists()  # nothing written until something changes


def test_a_settings_change_follows_language_and_detailed_log(built):
    from bounty_board import i18n

    built.services.settings.update(lambda s: (setattr(s, "language", "es"), setattr(s, "debug_log", True)))
    assert i18n.t("tray.quit") != "Quit"
    assert logging.getLogger(ROOT_LOGGER).level == logging.DEBUG


def test_close_releases_everything_and_can_run_twice(tmp_path, monkeypatch, caplog):
    monkeypatch.setattr(container, "system_locale_tag", lambda: "en_GB")
    result = container.build(tmp_path, tmp_path / "b.db", tmp_path / "settings.json")
    with caplog.at_level(logging.INFO, "bounty_board.bootstrap.container"):
        result.close()
        result.close()
    assert result.http.is_closed
    assert caplog.text.count("resources released") == 2
    with pytest.raises(PageWindowError, match="closing"):  # a lookup still running gets no new window
        result.page_window.read("https://tickets.test/regional")


@pytest.mark.regression
def test_close_stops_the_read_retries_and_build_allows_them_again(tmp_path, monkeypatch):
    """Retry waits ignored the shutdown, so lookup threads overran the scheduler's stop timeout."""
    monkeypatch.setattr(container, "system_locale_tag", lambda: "en_GB")
    result = container.build(tmp_path, tmp_path / "b.db", tmp_path / "settings.json")
    assert not http_retry.stopping.is_set()
    result.close()
    assert http_retry.stopping.is_set()
    container.build(tmp_path, tmp_path / "b.db", tmp_path / "settings.json").close()
    result = container.build(tmp_path, tmp_path / "b.db", tmp_path / "settings.json")
    try:
        assert not http_retry.stopping.is_set()
    finally:
        result.close()


@pytest.mark.regression
def test_a_step_that_fails_to_close_leaves_the_others_releasing(tmp_path, monkeypatch, caplog):
    """A window that raised while closing left the HTTP client and the database open."""
    monkeypatch.setattr(container, "system_locale_tag", lambda: "en_GB")
    result = container.build(tmp_path, tmp_path / "b.db", tmp_path / "settings.json")
    monkeypatch.setattr(result.page_window, "close", lambda: (_ for _ in ()).throw(RuntimeError("stuck")))
    disposed = []
    dispose = result.engine.dispose
    monkeypatch.setattr(result.engine, "dispose", lambda: (disposed.append(True), dispose()))
    with caplog.at_level(logging.INFO, "bounty_board.bootstrap.container"):
        result.close()
    assert result.http.is_closed and disposed == [True]
    assert "closing the page window failed" in caplog.text and "RuntimeError: stuck" in caplog.text
    assert "resources released, 1 step(s) failed" in caplog.text


def test_the_page_window_is_wired_into_the_ticket_pages(built, tmp_path):
    window = built.page_window
    assert window._storage == tmp_path / "page_window"
    assert window._log_file.name == "page-window.log"
    assert window._command()[-1] == READ_PAGE_FLAG
    assert built.services.prices._pages._browser is window


_START = """
import sys
from pathlib import Path
from bounty_board import __main__
from bounty_board.bootstrap import container
data = Path(sys.argv[1])
container.build(data, data / "bounty_board.db", data / "settings.json").close()
print(" ".join(sorted({m.split(".")[0] for m in sys.modules} & {%s})))
"""
HEAVY = ("alembic", "mako", "click", "rich", "pygments", "cookiecutter")
"""Libraries a start doesn't use; loading them took seconds of a cold start from a spinning disk."""


@pytest.mark.regression
def test_a_start_on_an_up_to_date_database_loads_no_unused_library(tmp_path):
    """Alembic is loaded only to upgrade, and httpx's command line (click, rich, pygments) isn't installed to run."""
    script = _START % ", ".join(repr(name) for name in HEAVY)
    env = {**os.environ, paths.HOME_ENV: str(tmp_path)}

    def start() -> str:
        done = subprocess.run(
            [sys.executable, "-c", script, str(tmp_path)],
            capture_output=True,
            text=True,
            timeout=120,
            env=env,
            check=False,
        )
        assert done.returncode == 0, done.stderr
        return done.stdout.strip()

    assert "alembic" in start()  # the first start creates the database
    assert start() == ""
