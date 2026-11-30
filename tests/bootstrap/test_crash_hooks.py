#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:13.464068
Revised: 2026/11/15 00:18:17.477522

Crash hooks: exceptions escaping threads, the main program, finalisers and
the window's event loop are logged with their traceback, then passed on.
"""

import asyncio
import sys
import threading
from types import SimpleNamespace

import pytest

from bounty_board.bootstrap import crash_hooks


@pytest.fixture
def hooks():
    crash_hooks.install()
    yield
    crash_hooks.uninstall()


def test_a_thread_crash_is_logged_with_its_traceback(hooks, caplog, monkeypatch):
    seen = []
    monkeypatch.setitem(crash_hooks._originals, "thread", seen.append)

    def boom():
        raise RuntimeError("boom")

    with caplog.at_level("ERROR", logger="bounty_board.crash"):
        worker = threading.Thread(target=boom, name="bounty-board-test")
        worker.start()
        worker.join()
    assert "uncaught exception in thread bounty-board-test" in caplog.text and "boom" in caplog.text
    assert caplog.records[-1].exc_info[0] is RuntimeError and len(seen) == 1  # passed on


def test_sys_excepthook_logs_and_calls_the_original(hooks, caplog, monkeypatch):
    seen = []
    monkeypatch.setitem(crash_hooks._originals, "sys", lambda *a: seen.append(a))
    error = ValueError("bad")
    with caplog.at_level("ERROR", logger="bounty_board.crash"):
        sys.excepthook(ValueError, error, None)
    assert "uncaught exception" in caplog.text and seen == [(ValueError, error, None)]


@pytest.mark.parametrize("kind", [KeyboardInterrupt, SystemExit])
def test_keyboard_interrupt_is_not_logged_as_a_crash(hooks, caplog, monkeypatch, kind):
    seen = []
    monkeypatch.setitem(crash_hooks._originals, "sys", lambda *a: seen.append(a))
    with caplog.at_level("ERROR", logger="bounty_board.crash"):
        sys.excepthook(kind, kind(), None)
    assert caplog.records == [] and len(seen) == 1


def test_unraisable_is_logged_as_warning(hooks, caplog, monkeypatch):
    seen = []
    monkeypatch.setitem(crash_hooks._originals, "unraisable", seen.append)
    unraisable = SimpleNamespace(
        exc_type=OSError, exc_value=OSError("closed"), exc_traceback=None, err_msg="x", object=None
    )
    with caplog.at_level("WARNING", logger="bounty_board.crash"):
        sys.unraisablehook(unraisable)
    assert caplog.records[0].levelname == "WARNING" and "x" in caplog.text and seen == [unraisable]


def test_asyncio_handler_logs_a_failed_task(caplog, monkeypatch):
    loop = asyncio.new_event_loop()
    try:
        crash_hooks.install_asyncio(loop)
        handler = loop.get_exception_handler()
        with caplog.at_level("ERROR"):
            handler(loop, {"message": "Task exception was never retrieved", "exception": RuntimeError("lost")})
            handler(loop, {"message": "only a message"})
        assert "Task exception was never retrieved" in caplog.text and "lost" in caplog.text
        assert "only a message" in caplog.text and caplog.records[1].exc_info is None
        # once each, on the app's logger: the loop's own handler used to log every failure a second time
        assert [r.name for r in caplog.records] == ["bounty_board.crash", "bounty_board.crash"]
    finally:
        loop.close()


def test_install_twice_keeps_the_real_originals():
    before = threading.excepthook
    crash_hooks.install()
    crash_hooks.install()
    crash_hooks.uninstall()
    assert threading.excepthook is before


def test_uninstall_restores_the_originals():
    before = threading.excepthook, sys.excepthook, sys.unraisablehook
    crash_hooks.install()
    assert threading.excepthook is not before[0]
    crash_hooks.uninstall()
    assert (threading.excepthook, sys.excepthook, sys.unraisablehook) == before


def test_uninstalling_without_installing_changes_nothing():
    before = (threading.excepthook, sys.excepthook, sys.unraisablehook)
    crash_hooks.uninstall()
    assert (threading.excepthook, sys.excepthook, sys.unraisablehook) == before
