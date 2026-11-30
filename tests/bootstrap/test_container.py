#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 17:00:05.228500
Revised: 2026/11/15 00:18:17.163209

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

import httpx
import pytest
from sqlalchemy import inspect

from bounty_board.adapters import http_retry
from bounty_board.adapters.clavren.server import LICENCE_SERVER
from bounty_board.adapters.page_window import READ_PAGE_FLAG, PageWindowError
from bounty_board.adapters.sqlite.tables import Base
from bounty_board.bootstrap import container, paths
from bounty_board.bootstrap.logging_setup import ROOT_LOGGER
from bounty_board.domain.licence import LicenceKind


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


def test_the_licence_is_clavrens_kept_in_the_data_folder(built, tmp_path):
    licence = built.services.licence
    assert licence.status().kind is LicenceKind.NEEDS_ACTIVATION
    assert licence._config.product == container.LICENCE_PRODUCT == "bounty-board"
    assert licence._config.platform.startswith("windows-") and licence._config.device_name
    assert licence._store._path == tmp_path / container.LICENCE_FILE
    assert licence._server._base == LICENCE_SERVER
    assert set(licence._crypto._trusted) == {"v1", "v2"}
    assert built.services.licence_checks._licence is licence


def test_the_scheduler_waits_for_the_licence(built):
    assert built.services.scheduler._allowed() is False


def test_close_stops_the_licence_checks(tmp_path, monkeypatch):
    monkeypatch.setattr(container, "system_locale_tag", lambda: "en_GB")
    result = container.build(tmp_path, tmp_path / "b.db", tmp_path / "settings.json")
    stopped = []
    monkeypatch.setattr(result.services.licence_checks, "stop", lambda: stopped.append(True))
    result.close()
    assert stopped == [True]


@pytest.mark.parametrize(
    ("machine", "named"), [("AMD64", "windows-x86_64"), ("ARM64", "windows-aarch64"), ("", "windows-unknown")]
)
def test_the_platform_is_named_as_clavren_expects(tmp_path, monkeypatch, machine, named):
    monkeypatch.setattr(container.platform, "machine", lambda: machine)
    with httpx.Client() as http:
        assert container.build_licence(tmp_path, http)._config.platform == named


def test_the_computer_is_named_after_windows_name(tmp_path, monkeypatch):
    monkeypatch.setenv("COMPUTERNAME", "ANA-LAPTOP")
    with httpx.Client() as http:
        assert container.build_licence(tmp_path, http)._config.device_name == "ANA-LAPTOP"


def test_the_update_check_reads_github_and_is_run_by_the_scheduler(built):
    from bounty_board.adapters.app_version import app_version
    from bounty_board.adapters.github_releases import DEFAULT_URL

    updates = built.services.updates
    assert updates._feed._url == DEFAULT_URL and updates.current_version == app_version()
    assert built.services.scheduler._updates is updates


def test_the_releases_address_can_be_replaced_for_tests(tmp_path, monkeypatch):
    monkeypatch.setenv("BOUNTY_BOARD_RELEASES_URL", "http://127.0.0.1:9/latest.json")
    monkeypatch.setattr(container, "system_locale_tag", lambda: "en_GB")
    level = logging.getLogger(ROOT_LOGGER).level
    built = container.build(tmp_path, tmp_path / "bounty_board.db", tmp_path / "settings.json")
    try:
        assert built.services.updates._feed._url == "http://127.0.0.1:9/latest.json"
    finally:
        built.close()
        logging.getLogger(ROOT_LOGGER).setLevel(level)


def test_closing_stops_an_update_download_before_the_http_client(built, monkeypatch):
    order = []
    monkeypatch.setattr(built.services.installs, "stop", lambda: order.append("download"))
    close = built.http.close
    monkeypatch.setattr(built.http, "close", lambda: (order.append("http"), close()))
    built.close()
    assert order == ["download", "http"]


def test_updates_go_in_the_data_folder_and_install_only_from_a_built_app(built, tmp_path):
    installs = built.services.installs
    assert installs._dir == tmp_path / "updates" and not installs.supported  # the tests run from source


@pytest.mark.regression
def test_a_build_that_fails_lets_go_of_the_database_and_the_connections(tmp_path, monkeypatch):
    """Both were opened before anything could fail and handed to nobody: a failed start left them open."""
    closed = []
    http = container.httpx.Client

    class Client(http):
        def close(self):
            closed.append("http")
            super().close()

    def broken(engine):
        monkeypatch.setattr(engine, "dispose", lambda: closed.append("database"), raising=False)
        raise RuntimeError("migration failed")

    monkeypatch.setattr(container.httpx, "Client", Client)
    monkeypatch.setattr(container, "migrate", broken)
    with pytest.raises(RuntimeError, match="migration failed"):
        container.build(tmp_path, tmp_path / "bounty_board.db", tmp_path / "settings.json")
    assert closed == ["http", "database"]


@pytest.mark.regression
def test_close_writes_out_the_settings_changed_last(tmp_path, monkeypatch):
    """Used to be: settings were written on the caller's thread, so nothing was ever pending at shutdown. Now a change
    may still be queued for the writer when the app quits; close writes it out before the database goes."""
    import json

    monkeypatch.setattr(container, "system_locale_tag", lambda: "en_GB")
    result = container.build(tmp_path, tmp_path / "b.db", tmp_path / "settings.json")
    result.services.settings.update(lambda s: setattr(s, "theme", "nord"))
    result.close()
    assert json.loads((tmp_path / "settings.json").read_text(encoding="utf-8"))["theme"] == "nord"
