#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 17:00:05.228500
Revised: 2026/10/27 14:02:37.887224

The composition root: ``build`` wires a working app on a fresh data folder
(migrated database, settings file, the real adapters) without going online,
and ``close`` stops the background work and releases every resource, safely
more than once.
"""

import logging

import pytest
from sqlalchemy import inspect

from bounty_board.adapters.page_window import READ_PAGE_FLAG, PageWindowError
from bounty_board.adapters.sqlite.tables import Base
from bounty_board.bootstrap import container
from bounty_board.bootstrap.logging_setup import ROOT_LOGGER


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


def test_the_page_window_is_wired_into_the_ticket_pages(built, tmp_path):
    window = built.page_window
    assert window._storage == tmp_path / "page_window"
    assert window._log_file.name == "page-window.log"
    assert window._command()[-1] == READ_PAGE_FLAG
    assert built.services.prices._pages._browser is window
