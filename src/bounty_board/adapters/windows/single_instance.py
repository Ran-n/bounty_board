#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.108013
Revised: 2026/11/02 08:40:59.892051

One running copy per user. The first instance holds a lock file and listens
on a loopback port; a second launch finds the lock taken, asks the first one
to show its window, and exits.
"""

import logging
import socket
import sys
import threading
from collections.abc import Callable
from pathlib import Path

logger = logging.getLogger("bounty_board.adapters.windows.single_instance")

SHOW = b"show\n"
READ_TIMEOUT_S = 3.0
"""How long a connection may take to say something: a silent one must not block the next launch's request, nor
the clean-up at exit."""


class SingleInstance:
    def __init__(self, lock_path: Path) -> None:
        self._lock_path = lock_path
        self._port_path = lock_path.with_suffix(".port")
        self._lock_file = None
        self._server: socket.socket | None = None
        self._thread: threading.Thread | None = None
        self._port = ""
        """The port written to the .port file; empty until ``listen()``."""

    def acquire(self) -> bool:
        """True when this is the only instance; the lock is held until ``release()``."""
        handle = open(self._lock_path, "a+b")  # noqa: SIM115 -- held open for the process lifetime
        try:
            _lock(handle)
        except OSError:
            handle.close()
            logger.info("another instance is already running")
            return False
        self._lock_file = handle
        return True

    def listen(self, on_show: Callable[[], None]) -> None:
        server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        server.bind(("127.0.0.1", 0))
        server.listen(1)
        self._server = server
        self._port = str(server.getsockname()[1])
        self._port_path.write_text(self._port, encoding="ascii")
        self._thread = threading.Thread(
            target=self._serve, args=(server, on_show), name="bounty-board-ipc", daemon=True
        )
        self._thread.start()

    def ask_existing_to_show(self) -> bool:
        try:
            port = int(self._port_path.read_text(encoding="ascii"))
            with socket.create_connection(("127.0.0.1", port), timeout=3) as conn:
                conn.sendall(SHOW)
        except (OSError, ValueError) as ex:
            logger.warning("could not reach the running instance: %s", ex)
            return False
        return True

    def release(self) -> None:
        if self._server is not None:
            self._server.close()
            self._server = None
        if self._thread is not None:
            self._thread.join(timeout=3)
            self._thread = None
        self._forget_port()  # before the lock goes: the next instance can only write its own after that
        if self._lock_file is not None:
            try:
                _unlock(self._lock_file)
            finally:
                self._lock_file.close()
                self._lock_file = None
        logger.debug("instance lock released")

    def _forget_port(self) -> None:
        """Delete the .port file if it is still the one this instance wrote."""
        if not self._port:
            return
        port, self._port = self._port, ""
        try:
            if self._port_path.read_text(encoding="ascii") == port:
                self._port_path.unlink()
        except FileNotFoundError:
            pass  # already gone: nothing stale is left
        except OSError as ex:
            logger.warning("could not remove the port file: %s", ex)

    @staticmethod
    def _serve(server: socket.socket, on_show: Callable[[], None]) -> None:
        while True:
            try:
                conn, _ = server.accept()
            except OSError:
                return  # server socket closed by release()
            with conn:
                try:
                    conn.settimeout(READ_TIMEOUT_S)
                    data = conn.recv(16)
                except OSError as ex:  # TimeoutError included
                    logger.warning("instance message lost: %s", ex)
                    continue
            if data == SHOW:
                logger.info("second launch: showing the window")
                try:
                    on_show()
                except Exception:  # noqa: BLE001 - one failed show must not end the listener
                    logger.exception("showing the window for a second launch failed")


if sys.platform == "win32":
    import msvcrt

    def _lock(handle) -> None:
        handle.seek(0)
        msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)

    def _unlock(handle) -> None:
        handle.seek(0)
        msvcrt.locking(handle.fileno(), msvcrt.LK_UNLCK, 1)

else:
    import fcntl

    def _lock(handle) -> None:
        fcntl.flock(handle.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)

    def _unlock(handle) -> None:
        fcntl.flock(handle.fileno(), fcntl.LOCK_UN)
