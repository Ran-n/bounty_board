#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 01:50:52.799786
Revised: 2026/11/01 17:05:20.401840

The proactor transport patch: a peer reset during the socket shutdown still
detaches the transport from its server, so ``wait_closed()`` returns and the app
can exit after its window is destroyed.
"""

import asyncio
import socket
import sys
from asyncio import proactor_events
from types import SimpleNamespace
from unittest.mock import MagicMock

import pytest

from bounty_board.adapters.windows import socket_close

RESET = ConnectionResetError(10054, "An existing connection was forcibly closed by the remote host")
windows_only = pytest.mark.skipif(sys.platform != "win32", reason="proactor loop is Windows-only")


@pytest.fixture
def patched(monkeypatch):
    transport = proactor_events._ProactorBasePipeTransport
    monkeypatch.setattr(transport, "_call_connection_lost", transport._call_connection_lost)
    socket_close.install()
    return transport


def fake_transport(shutdown_error=None):
    sock = MagicMock()
    sock.fileno.return_value = 5
    sock.shutdown.side_effect = shutdown_error
    return SimpleNamespace(_called_connection_lost=False, _protocol=MagicMock(), _sock=sock, _server=MagicMock()), sock


@windows_only
def test_install_replaces_the_proactor_method(patched):
    assert patched._call_connection_lost is socket_close._call_connection_lost


def test_install_is_a_no_op_outside_windows(monkeypatch):
    transport = proactor_events._ProactorBasePipeTransport
    original = transport._call_connection_lost
    monkeypatch.setattr(sys, "platform", "linux")
    socket_close.install()
    assert transport._call_connection_lost is original


def test_a_reset_during_shutdown_still_finishes_the_clean_up(caplog):
    transport, sock = fake_transport(RESET)
    server = transport._server
    with caplog.at_level("INFO", logger="bounty_board.adapters.windows.socket_close"):
        socket_close._call_connection_lost(transport, None)
    transport._protocol.connection_lost.assert_called_once_with(None)
    sock.close.assert_called_once()
    server._detach.assert_called_once_with(transport)
    assert (transport._sock, transport._server, transport._called_connection_lost) == (None, None, True)
    assert "window connection closed by the client" in caplog.text


def test_a_clean_close_shuts_the_socket_down_and_detaches():
    transport, sock = fake_transport()
    server = transport._server
    socket_close._call_connection_lost(transport, None)
    sock.shutdown.assert_called_once_with(socket.SHUT_RDWR)
    server._detach.assert_called_once_with(transport)


def test_other_socket_errors_are_not_swallowed():
    transport, _ = fake_transport(OSError(10022, "invalid argument"))
    with pytest.raises(OSError, match="invalid argument"):
        socket_close._call_connection_lost(transport, None)


def test_a_second_call_does_nothing():
    transport, sock = fake_transport()
    socket_close._call_connection_lost(transport, None)
    transport._protocol.connection_lost.reset_mock()
    socket_close._call_connection_lost(transport, None)
    transport._protocol.connection_lost.assert_not_called()
    sock.close.assert_called_once()


def test_an_already_closed_socket_is_not_shut_down():
    transport, sock = fake_transport()
    sock.fileno.return_value = -1
    socket_close._call_connection_lost(transport, None)
    sock.shutdown.assert_not_called()
    sock.close.assert_called_once()


@windows_only
def test_server_wait_closed_returns_after_a_client_reset(patched, monkeypatch):
    """The real hang: Flet's ``server.wait_closed()`` after the window's socket was reset."""

    def reset_on_shutdown(self, how):
        raise RESET

    monkeypatch.setattr(socket.socket, "shutdown", reset_on_shutdown)

    async def scenario():
        gone = asyncio.Event()

        async def handle(reader, writer):
            try:
                await reader.read()
            finally:
                writer.close()
                gone.set()

        server = await asyncio.start_server(handle, "127.0.0.1", 0)
        client = socket.create_connection(server.sockets[0].getsockname())
        await asyncio.sleep(0.1)
        client.close()
        await asyncio.wait_for(gone.wait(), 5)
        await asyncio.sleep(0.1)
        server.close()
        await asyncio.wait_for(server.wait_closed(), 5)

    asyncio.run(scenario())


def test_a_transport_without_a_server_closes_cleanly():
    sock = MagicMock()
    sock.fileno.return_value = 5
    transport = SimpleNamespace(_called_connection_lost=False, _protocol=MagicMock(), _sock=sock, _server=None)
    socket_close._call_connection_lost(transport, None)
    sock.close.assert_called_once()
    assert transport._called_connection_lost is True
