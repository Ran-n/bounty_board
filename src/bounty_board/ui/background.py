#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 12:00:00.000000
Revised: 2026/11/15 00:17:52.367591

Slow work (the network, SMTP) away from the UI. Flet runs a sync event handler on the UI loop, so a handler
that waits for a server freezes the whole window: it hands the wait to ``run_off_ui``, which runs it on a
named thread and brings the outcome back to the page's event loop.
"""

import logging
import threading
from collections.abc import Callable

import flet as ft

from bounty_board.application.failures import unexpected_failure_text

logger = logging.getLogger("bounty_board.ui.background")

_closing: list[ft.Page] = []
"""Windows that are closing: nothing more is shown in them (their session ends with the window)."""


def window_closing(page: ft.Page) -> None:
    """Called once the window starts to close: outcomes that arrive after this are logged and dropped."""
    _closing.append(page)


def _start(name: str, target: Callable[[], None]) -> None:
    threading.Thread(target=target, name=name, daemon=True).start()


def _deliver(page: ft.Page, name: str, show: Callable[[], None]) -> None:
    async def run() -> None:
        if any(p is page for p in _closing):
            logger.info("outcome of %s not shown: the window is closing", name)
            return
        show()

    try:
        page.run_task(run)
    except RuntimeError as ex:  # the window closed meanwhile
        logger.info("outcome of %s not shown: window already closed (%s)", name, ex)


def run_off_ui[T](
    page: ft.Page,
    name: str,
    work: Callable[[], T],
    done: Callable[[T | None, Exception | None], None],
    expected: tuple[type[Exception], ...] = (),
    *,
    label: str | None = None,
    gate: threading.Semaphore | None = None,
) -> None:
    """Run ``work`` on a thread called ``name``, then ``done(result, error)`` on the page's event loop.

    ``error`` is what ``work`` raised, else ``None``. The ``expected`` kinds are logged as warnings (they are
    already in words); any other is a bug, logged in full. Either way ``done`` runs, so the control that
    started the work can always be switched back on.

    ``label`` is what the log calls the work when ``name`` (the thread's) is not enough, e.g. which event;
    ``gate`` limits how many such jobs read at once (the rest wait their turn on their own threads).
    """
    what = label or name

    def worker() -> None:
        result, error = None, None
        try:
            if gate is None:
                result = work()
            else:
                with gate:
                    result = work()
        except expected as ex:
            logger.warning("%s failed: %s", what, ex)
            error = ex
        except Exception as ex:  # a bug: logged in full, and the control works again instead of staying busy
            logger.exception("%s failed", what)
            error = ex
        _deliver(page, what, lambda: done(result, error))

    _start(name, worker)


def unexpected_text(error: Exception | None) -> str:
    """What to show when background work failed in a way its caller has no words for: the vault failing, or a
    bug (whose details ``run_off_ui`` logged)."""
    assert error is not None  # asserted for the type checker: callers ask only after a failure
    return unexpected_failure_text(error)
