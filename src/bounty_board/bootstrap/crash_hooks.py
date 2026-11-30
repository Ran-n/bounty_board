#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:13.074725
Revised: 2026/11/15 00:17:48.503326

Routes errors that would otherwise only reach a stderr nobody sees (the app
runs windowless) into the log: exceptions escaping a thread or the main
program, exceptions Python can't raise (in ``__del__`` and finalisers), and
failed asyncio tasks. Each is logged on ``bounty_board.crash`` with its
traceback, then handed to the original hook, so nothing changes but the
visibility.
"""

import asyncio
import logging
import sys
import threading
from types import TracebackType
from typing import Any

logger = logging.getLogger("bounty_board.crash")

_originals: dict[str, Any] = {}


def install() -> None:
    """Set the thread, interpreter and unraisable hooks; ``uninstall`` puts the originals back."""
    if _originals:
        return
    _originals.update(thread=threading.excepthook, sys=sys.excepthook, unraisable=sys.unraisablehook)
    threading.excepthook = _thread_hook
    sys.excepthook = _sys_hook
    sys.unraisablehook = _unraisable_hook


def uninstall() -> None:
    if not _originals:
        return
    threading.excepthook = _originals["thread"]
    sys.excepthook = _originals["sys"]
    sys.unraisablehook = _originals["unraisable"]
    _originals.clear()


def install_asyncio(loop: asyncio.AbstractEventLoop) -> None:
    """Log what fails inside the window's event loop (a task nobody awaited, a broken callback).

    The loop's own handler isn't called after it: it only logs the same failure again, on ``asyncio``."""

    def handle(_loop: asyncio.AbstractEventLoop, context: dict[str, Any]) -> None:
        error = context.get("exception")
        exc_info = (type(error), error, error.__traceback__) if error is not None else None
        logger.error("asyncio: %s", context.get("message", "unknown error"), exc_info=exc_info)

    loop.set_exception_handler(handle)


def _thread_hook(args: threading.ExceptHookArgs) -> None:
    name = args.thread.name if args.thread is not None else "?"
    # typeshed types exc_value as optional; without it there is no exception to log, so no traceback either
    exc_info = (args.exc_type, args.exc_value, args.exc_traceback) if args.exc_value is not None else None
    logger.error("uncaught exception in thread %s", name, exc_info=exc_info)
    _originals["thread"](args)


def _sys_hook(kind: type[BaseException], value: BaseException, tb: TracebackType | None) -> None:
    if not issubclass(kind, KeyboardInterrupt | SystemExit):  # an interrupt or exit is not a crash
        logger.error("uncaught exception", exc_info=(kind, value, tb))
    _originals["sys"](kind, value, tb)


def _unraisable_hook(unraisable: Any) -> None:
    logger.warning(
        "%s: %r",
        unraisable.err_msg or "exception ignored",
        unraisable.object,
        exc_info=(unraisable.exc_type, unraisable.exc_value, unraisable.exc_traceback),
    )
    _originals["unraisable"](unraisable)
