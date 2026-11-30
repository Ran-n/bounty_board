#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 23:21:24.099847
Revised: 2026/11/15 00:17:53.750680

The view loader: a view's data is read off the UI thread and shown on the page's event loop. A view says what it
shows (``load``, a function of the arguments the view captured on the loop, returning an immutable snapshot that
reads the database on a worker) and how to show it (``show``, on the loop). Asking again while a read runs does not
start a second read: one more read follows the first, with the newest arguments, and the first's result, older than
that request, is dropped. A failed read is logged (``run_off_ui``) and shown as a message; the content on screen
stays as it was.
"""

from collections.abc import Callable
from typing import cast

import flet as ft

from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui, unexpected_text

LOAD_THREAD = "bounty-board-load"
"""Thread name of every read a view makes; one per view at a time, so the names never collide meaningfully."""


class ViewLoader[A, T]:
    def __init__(self, page: ft.Page, view: str, load: Callable[[A], T], show: Callable[[T], None]) -> None:
        """``view`` names what is read, for the log; ``load`` runs on a worker with the arguments of its request,
        ``show`` on the page's loop with its snapshot."""
        self._page = page
        self._view = view
        self._load = load
        self._show = show
        self._running = False
        self._pending: tuple[A] | None = None
        """The arguments of a request made while a read was running (wrapped, so ``None`` is a valid argument)."""
        self._loaded = False

    @property
    def loaded(self) -> bool:
        """Whether a snapshot was shown: until then the view shows its loading state."""
        return self._loaded

    def request(self, args: A) -> None:
        """Read the view's data again, with ``args`` (called on the loop). Never more than one read at a time."""
        if self._running:
            self._pending = (args,)
            return
        self._start(args)

    def _start(self, args: A) -> None:
        self._running = True
        run_off_ui(self._page, LOAD_THREAD, lambda: self._load(args), self._done, label=f"reading {self._view}")

    def _done(self, result: T | None, error: Exception | None) -> None:
        self._running = False
        if self._pending is not None:  # asked for again meanwhile: this read is older than that request, so dropped
            (args,) = self._pending
            self._pending = None
            self._start(args)
            return
        if error is not None:  # run_off_ui has logged it in full; the user is told in words
            tk.show_message(self._page, unexpected_text(error), error=True)
            return
        self._loaded = True
        self._show(cast(T, result))  # no error: the read returned its snapshot
