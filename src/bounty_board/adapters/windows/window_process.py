#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 14:02:37.117836
Revised: 2026/11/15 00:17:42.022827

A pywebview window (the Edge WebView2 engine that comes with Windows) in a
second copy of the app.

pywebview must own its process's main thread, which Flet already uses, so
each window runs in a copy of the app started with a flag of its own. The app
listens on 127.0.0.1; the port, a one-time secret and the window's settings
go to the copy in an environment variable (``start``, read back and removed
there by ``settings``), and the copy answers with one JSON message carrying
the secret (``sender``). Anything that connects without the secret is
ignored (``listen``). The copy's own log lines go to a log file of its own,
moved aside to ``<name>.1`` once it reaches ``MAX_LOG_BYTES`` so it can't grow
without end.

Shared by the TCG+ sign-in window and the hidden page window.
"""

import hmac
import json
import logging
import os
import socket
import subprocess
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path
from typing import Any

logger = logging.getLogger("bounty_board.adapters.windows.window_process")

NO_CONSOLE = getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000)
MAX_MESSAGE = 64_000
MAX_LOG_BYTES = 1_000_000
"""Size at which a window's log file is moved aside when the next window starts."""


@dataclass(frozen=True, slots=True)
class Outcome:
    """What ``listen`` got: the window's message, or else the exit code of a window that ended without one."""

    message: dict[str, Any] | None = None
    exit_code: int | None = None


NOT_PASSED_ON = frozenset({"PYTHONINSPECT"})
"""Set by the packaged executable for its own Python; a copy left inspecting after its window closes never ends."""


def start(command: list[str], env_name: str, config: dict[str, Any], log_file: Path, popen: Callable[..., Any]) -> Any:
    """Start the copy with ``config`` in ``env_name``, its output going to ``log_file``. Raises ``OSError``."""
    env = {**{k: v for k, v in os.environ.items() if k not in NOT_PASSED_ON}, env_name: json.dumps(config)}
    log_file.parent.mkdir(parents=True, exist_ok=True)
    _rotate(log_file)
    with log_file.open("ab") as log:  # the window keeps its own handle
        return popen(command, env=env, stdout=log, stderr=log, close_fds=True, creationflags=NO_CONSOLE)


def _rotate(log_file: Path) -> None:
    """Move a full ``log_file`` to ``<name>.1`` (replacing the older one); a file still held open stays put."""
    try:
        if log_file.stat().st_size < MAX_LOG_BYTES:
            return
        log_file.replace(log_file.with_name(log_file.name + ".1"))
    except FileNotFoundError:
        return
    except OSError as ex:
        logger.warning("could not move the full window log %s aside, appending to it: %s", log_file.name, ex)


def settings(env_name: str) -> dict[str, Any]:
    """The copy's settings, removed from its environment so the secret doesn't linger. Raises ``KeyError``,
    ``ValueError``."""
    config = json.loads(os.environ.pop(env_name))
    if not isinstance(config, dict):
        raise ValueError(f"{env_name} is not an object")
    return config


def listen(
    server: socket.socket,
    process: Any,
    secret: str,
    stop: Callable[[], bool],
    what: str,
    limit: int = MAX_MESSAGE,
) -> Outcome | None:
    """The first message carrying ``secret``; the exit code once the window ends without one; ``None`` once
    ``stop()`` says so. ``server`` must have a timeout, which is how often ``stop`` and the process are checked."""
    while not stop():
        code = process.poll()
        if code is not None:
            # The window may have answered just before it ended: read what is already waiting first.
            message = _answer(server, secret, what, limit, wait=False)
            if stop():
                return None
            return Outcome(message=message) if message is not None else Outcome(exit_code=code)
        message = _answer(server, secret, what, limit, wait=True)
        if message is not None:
            return Outcome(message=message)
    return None


def _answer(server: socket.socket, secret: str, what: str, limit: int, *, wait: bool) -> dict[str, Any] | None:
    """The message of one connection, if it carries ``secret``; ``wait`` False only takes one already queued."""
    timeout = server.gettimeout()
    try:
        if not wait:
            server.settimeout(0)
        conn, _ = server.accept()
    except (TimeoutError, BlockingIOError):
        return None
    finally:
        server.settimeout(timeout)
    message = receive(conn, what, limit)
    if message is None or not hmac.compare_digest(str(message.get("secret", "")).encode(), secret.encode()):
        logger.warning("ignored a connection to the %s port without the window's secret", what)
        return None
    return message


def receive(conn: socket.socket, what: str, limit: int = MAX_MESSAGE) -> dict[str, Any] | None:
    with conn:
        conn.settimeout(5)
        chunks: list[bytes] = []
        size = 0
        try:
            while size <= limit and (chunk := conn.recv(65536)):
                chunks.append(chunk)
                size += len(chunk)
            if size > limit:
                logger.warning("ignored a message over %d bytes on the %s port", limit, what)
                return None
            message = json.loads(b"".join(chunks))
        except (OSError, ValueError) as ex:
            logger.warning("unreadable message on the %s port: %r", what, ex)
            return None
    return message if isinstance(message, dict) else None


def sender(port: int, secret: str) -> Callable[[dict[str, Any]], None]:
    """How the copy answers the app: one message, the secret added."""

    def send(message: dict[str, Any]) -> None:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=5) as conn:
                # Raw UTF-8: escaped, a page's non-Latin text would take up to six times the room.
                conn.sendall(json.dumps({"secret": secret, **message}, ensure_ascii=False).encode())
        except OSError as ex:
            logger.error("could not reach the app on port %d: %s", port, ex)

    return send


def end(process: Any, grace: float, what: str) -> None:
    """Give the window ``grace`` seconds to close by itself, then end it."""
    try:
        process.wait(timeout=grace)
        return
    except subprocess.TimeoutExpired:
        pass
    try:
        process.kill()
        process.wait(timeout=5)
    except (OSError, subprocess.TimeoutExpired) as ex:
        logger.error("could not end the %s: %s", what, ex)


def evaluate(window: Any, script: str) -> Any:
    """``script``'s value in the window, or ``None`` while it can't run (pages throw while navigating)."""
    try:
        return window.evaluate_js(script)
    except Exception as ex:  # the caller's next tick tries again
        logger.debug("script not run yet: %r", ex)
        return None
