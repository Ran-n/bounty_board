#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 14:02:37.250306
Revised: 2026/11/11 17:09:35.723129

Test doubles for a window's second process (``adapters.windows.window_process``).
"""

import json
import socket
import subprocess
import threading


class FakeProcess:
    """The window's process: ``exit_code`` once it has ended."""

    def __init__(self) -> None:
        self.exit_code: int | None = None
        self.killed = False
        self.ended = threading.Event()

    def poll(self) -> int | None:
        return self.exit_code

    def wait(self, timeout: float | None = None) -> int:
        if not self.ended.wait(timeout):
            raise subprocess.TimeoutExpired("window", timeout)
        return self.exit_code

    def kill(self) -> None:
        self.killed = True
        self.end(1)

    def end(self, code: int) -> None:
        self.exit_code = code
        self.ended.set()


class FakeStarter:
    """Stands in for ``Popen``: records the start (``config`` is what ``env_name`` carried), gives it a new
    ``process``, then plays ``script`` against the app's socket."""

    def __init__(self, env_name: str, script=None) -> None:
        self.env_name = env_name
        self.script = script
        self.process = FakeProcess()
        self.config: dict = {}
        self.args: list[str] = []
        self.env: dict[str, str] = {}
        self.starts = 0

    def __call__(self, args, env, **kwargs):
        self.args = args
        self.env = env
        self.config = json.loads(env[self.env_name])
        self.starts += 1
        if self.starts > 1:
            self.process = FakeProcess()
        if self.script is not None:
            threading.Thread(target=self.script, args=(self,), daemon=True).start()
        return self.process

    def send(self, message: dict, secret: str | None = None) -> None:
        with socket.create_connection(("127.0.0.1", self.config["port"]), timeout=5) as conn:
            conn.sendall(json.dumps({"secret": secret or self.config["secret"], **message}).encode())

    def wait_started(self) -> None:
        while not self.config:
            threading.Event().wait(0.01)
