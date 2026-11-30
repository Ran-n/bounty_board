#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 23:21:24.247863
Revised: 2026/11/15 00:18:37.617560

The view loader (``ui.loader.ViewLoader``) and what the window does with its outcomes: a read runs off the event loop,
asks made meanwhile coalesce into one more read, a stale result is dropped, a failed read is logged and told in
words, and nothing is shown once the window is closing.
"""

import logging
from unittest.mock import MagicMock

import pytest

from bounty_board.i18n import t
from bounty_board.ui import background
from bounty_board.ui.loader import LOAD_THREAD, ViewLoader
from bounty_board.ui.views.regionals import RegionalsView
from tests.ui.conftest import run_now, texts


def _loader(page, reads, shown, fail=None):
    """A loader whose read returns its argument (and records it), and whose show records what it was given."""

    def read(arg):
        reads.append(arg)
        if fail is not None:
            raise fail
        return arg

    return ViewLoader(page, "things", read, shown.append)


def test_a_request_is_read_and_shown(fake_page):
    reads, shown = [], []
    loader = _loader(fake_page, reads, shown)
    loader.request("a")
    assert reads == ["a"] and shown == ["a"] and loader.loaded
    fake_page.update.assert_not_called()  # the loader shows; the view updates the page in its own show


def test_asks_made_during_a_read_coalesce_into_one_more_read(fake_page, held_loads):
    """Three asks while one read runs: that read's result is dropped (it is older than the asks) and the newest
    ask is read once more, so the window never shows a stale list nor reads twice at once."""
    reads, shown = [], []
    loader = _loader(fake_page, reads, shown)
    loader.request(1)
    assert len(held_loads) == 1
    loader.request(2)
    loader.request(3)
    assert len(held_loads) == 1, "no second read starts while one is under way"
    held_loads.run()
    assert reads == [1, 3] and shown == [3]


def test_a_read_is_never_started_twice_at_once(fake_page, held_loads):
    loader = _loader(fake_page, [], [])
    loader.request("x")
    loader.request("y")
    assert [name for name, _ in held_loads] == [LOAD_THREAD]


@pytest.mark.regression
def test_a_failed_read_is_logged_and_told_in_words(fake_page, caplog):
    """A failed read used to escape to the event loop (the view's list simply stayed empty): it is logged in full by
    ``run_off_ui``, and the user gets a message in words, not the exception's own text."""
    loader = _loader(fake_page, [], [], fail=RuntimeError("database is locked"))
    with caplog.at_level(logging.ERROR, logger="bounty_board.ui.background"):
        loader.request("x")
    assert not loader.loaded
    message = fake_page.show_dialog.call_args.args[0]
    assert message.content.value == t("failure.bug")
    assert "database is locked" not in message.content.value
    assert any("reading things failed" in r.getMessage() for r in caplog.records)


def test_the_first_paint_shows_loading_and_the_next_one_keeps_the_content(fake_page, held_loads, services):
    """A tab's first paint says it is loading; a later refresh keeps the cards on screen until the new data arrives."""
    view = RegionalsView(fake_page, services)
    assert t("common.loading") in texts(view.control)
    view.refresh()
    assert t("common.loading") in texts(view.control)
    held_loads.run()
    assert t("common.loading") not in texts(view.control)


def test_a_refresh_keeps_what_is_shown_until_the_new_read_arrives(fake_page, held_loads, services, seeded):
    view = RegionalsView(fake_page, services)
    view.refresh()
    held_loads.run()
    before = texts(view.control)
    assert t("common.loading") not in before
    view.refresh()
    assert texts(view.control) == before
    held_loads.run()
    assert texts(view.control) == before


def test_the_handler_returns_before_the_read_happens(fake_page, held_loads, services, monkeypatch):
    """Refresh only asks: the database is read when the worker runs, never on the event loop."""
    board_reads = MagicMock(return_value=[])
    monkeypatch.setattr(services.board, "regionals", board_reads)
    view = RegionalsView(fake_page, services)
    view.refresh()
    board_reads.assert_not_called()
    held_loads.run()
    board_reads.assert_called_once()


def test_nothing_is_shown_once_the_window_is_closing(fake_page, real_delivery, caplog):
    """A read that finishes while the window closes is logged and dropped: the page is no longer there to show it."""
    fake_page.run_task = run_now
    background.window_closing(fake_page)
    shown = []
    with caplog.at_level(logging.INFO, logger="bounty_board.ui.background"):
        background.run_off_ui(fake_page, "bounty-board-test", lambda: 1, lambda result, error: shown.append(result))
    assert shown == []
    assert any("the window is closing" in r.getMessage() for r in caplog.records)
