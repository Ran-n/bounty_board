#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 14:02:37.117836
Revised: 2026/10/27 14:02:37.117836

A pywebview window (the Edge WebView2 engine that comes with Windows) in a
second copy of the app.

pywebview must own its process's main thread, which Flet already uses, so
each window runs in a copy of the app started with a flag of its own. The app
listens on 127.0.0.1; the port, a one-time secret and the window's settings
go to the copy in an environment variable (``start``, read back and removed
there by ``settings``), and the copy answers with one JSON message carrying
the secret (``sender``). Anything that connects without the secret is
ignored (``listen``). The copy's own log lines go to a log file of its own.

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


@dataclass(frozen=True, slots=True)
class Outcome:
    """What ``listen`` got: the window's message, or else the exit code of a window that ended without one."""

    message: dict[str, Any] | None = None
    exit_code: int | None = None


def start(command: list[str], env_name: str, config: dict[str, Any], log_file: Path, popen: Callable[..., Any]) -> Any:
    """Start the copy with ``config`` in ``env_name``, its output going to ``log_file``. Raises ``OSError``."""
    env = {**os.environ, env_name: json.dumps(config)}
    log_file.parent.mkdir(parents=True, exist_ok=True)
    with log_file.open("ab") as log:  # the window keeps its own handle
        return popen(command, env=env, stdout=log, stderr=log, close_fds=True, creationflags=NO_CONSOLE)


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
            return None if stop() else Outcome(exit_code=code)
        try:
            conn, _ = server.accept()
        except TimeoutError:
            continue
        message = receive(conn, what, limit)
        if message is None or not hmac.compare_digest(str(message.get("secret", "")), secret):
            logger.warning("ignored a connection to the %s port without the window's secret", what)
            continue
        return Outcome(message=message)
    return None


def receive(conn: socket.socket, what: str, limit: int = MAX_MESSAGE) -> dict[str, Any] | None:
    with conn:
        conn.settimeout(5)
        data = b""
        try:
            while len(data) < limit and (chunk := conn.recv(65536)):
                data += chunk
            message = json.loads(data)
        except (OSError, ValueError) as ex:
            logger.warning("unreadable message on the %s port: %r", what, ex)
            return None
    return message if isinstance(message, dict) else None


def sender(port: int, secret: str) -> Callable[[dict[str, Any]], None]:
    """How the copy answers the app: one message, the secret added."""

    def send(message: dict[str, Any]) -> None:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=5) as conn:
                conn.sendall(json.dumps({"secret": secret, **message}).encode())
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
