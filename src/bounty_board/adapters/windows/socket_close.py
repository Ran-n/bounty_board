#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 01:50:52.725390
Revised: 2026/11/11 17:09:34.742395

The Flet client drops its socket as the window is destroyed, and on Windows the
proactor loop's ``_call_connection_lost`` then fails in ``sock.shutdown()`` with
a connection reset (WinError 10054). That error skips the rest of the clean-up,
so the transport is never detached from its server, Flet's
``server.wait_closed()`` waits forever and the process never exits.

``install()`` swaps in a copy of that method that treats the reset as what it
is, a peer that is already gone, and finishes the clean-up.
"""

import asyncio
import inspect
import logging
import socket
import sys
from asyncio import base_events, proactor_events

logger = logging.getLogger("bounty_board.adapters.windows.socket_close")

DETACH_TAKES_TRANSPORT = "transport" in inspect.signature(base_events.Server._detach).parameters
"""Python 3.13 made ``Server._detach`` take the transport; the packaged app runs Flet's Python 3.12."""


def install() -> None:
    """Patch the proactor transport once; a no-op outside Windows."""
    if sys.platform != "win32":
        return
    proactor_events._ProactorBasePipeTransport._call_connection_lost = _call_connection_lost
    logger.debug("proactor socket close patched")


def _call_connection_lost(self: asyncio.BaseTransport, exc: BaseException | None) -> None:
    """``asyncio.proactor_events._ProactorBasePipeTransport._call_connection_lost``, tolerating a peer reset."""
    if self._called_connection_lost:
        return
    try:
        self._protocol.connection_lost(exc)
    finally:
        if hasattr(self._sock, "shutdown") and self._sock.fileno() != -1:
            try:
                self._sock.shutdown(socket.SHUT_RDWR)
            except ConnectionResetError as ex:
                logger.info("window connection closed by the client: %s", ex)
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
