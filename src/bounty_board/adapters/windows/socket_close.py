#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 01:50:52.725390
Revised: 2026/11/15 00:17:40.708349

The Flet client drops its socket as the window is destroyed, and on Windows the
proactor loop's ``_call_connection_lost`` then fails in ``sock.shutdown()`` with
a connection reset (WinError 10054). That error skips the rest of the clean-up,
so the transport is never detached from its server, Flet's
``server.wait_closed()`` waits forever and the process never exits.

``install()`` swaps in a copy of that method that treats the reset as what it
is, a peer that is already gone, and finishes the clean-up.
"""

import inspect
import logging
import socket
import sys
from asyncio import base_events, proactor_events
from typing import Any

logger = logging.getLogger("bounty_board.adapters.windows.socket_close")

# Server._detach and the transport's _sock/_server/_called_connection_lost are CPython privates, absent from typeshed;
# the patch reaches them on purpose, so the transport is Any below and these two lines are the only ignores.
DETACH_TAKES_TRANSPORT = "transport" in inspect.signature(base_events.Server._detach).parameters  # pyright: ignore[reportAttributeAccessIssue]
"""Python 3.13 made ``Server._detach`` take the transport; the packaged app runs Flet's Python 3.12."""


def install() -> None:
    """Patch the proactor transport once; a no-op outside Windows."""
    if sys.platform != "win32":
        return
    proactor_events._ProactorBasePipeTransport._call_connection_lost = _call_connection_lost  # pyright: ignore[reportAttributeAccessIssue]
    logger.debug("proactor socket close patched")


def _call_connection_lost(self: Any, exc: BaseException | None) -> None:
    """``asyncio.proactor_events._ProactorBasePipeTransport._call_connection_lost``, tolerating a peer reset."""
    if self._called_connection_lost:
        return
    try:
        self._protocol.connection_lost(exc)
    finally:
        try:
            _shut_down(self._sock)
        finally:  # any other socket error still propagates, but never leaves the socket open or the server waiting
            _release(self)


def _shut_down(sock) -> None:
    if hasattr(sock, "shutdown") and sock.fileno() != -1:
        try:
            sock.shutdown(socket.SHUT_RDWR)
        except ConnectionResetError as ex:
            logger.info("window connection closed by the client: %s", ex)


def _release(self: Any) -> None:
    self._sock.close()
    self._sock = None
    server = self._server
    if server is not None:
        if DETACH_TAKES_TRANSPORT:
            server._detach(self)
        else:
            server._detach()
        self._server = None
    self._called_connection_lost = True
