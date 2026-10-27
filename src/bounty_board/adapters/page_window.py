#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 14:02:37.184432
Revised: 2026/10/27 14:02:37.184432

``PageWindow``: reads a web page in a hidden pywebview window (Edge
WebView2), for shops whose bot wall turns away scripted visitors (Tixr uses
DataDome). The real browser engine runs the wall's checks, so it lets the
window through, and the page's HTML comes back once it has loaded and its
scripts have had ``SETTLE_SECONDS`` to fill it in.

The window is never shown. It keeps one profile (``storage``), so the cookie
a bot wall hands out on the first visit is sent on later ones. A page still
showing a challenge (``CHALLENGED``) after ``LOAD_SECONDS`` is an error.

One window at a time, each in a copy of the app started with
``--read-page`` (``run_reader``; how, in ``windows.window_process``). The
URL and profile folder come in ``READ_PAGE_ENV``; the HTML or the error comes
back over the socket. The copy's own log lines go to ``page-window.log``.
"""

import logging
import secrets
import socket
import subprocess
import sys
import threading
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

from bounty_board.adapters.windows.window_process import Outcome, end, evaluate, listen, sender, settings, start

logger = logging.getLogger("bounty_board.adapters.page_window")

WHAT = "page window"
READ_PAGE_FLAG = "--read-page"
READ_PAGE_ENV = "BOUNTY_BOARD_READ_PAGE"
LOAD_SECONDS = 30.0
"""How long the window waits for the page to load past any challenge."""
SETTLE_SECONDS = 2.0
"""How long the page's scripts get after it has loaded."""
TICK_SECONDS = 0.5
WAIT_SECONDS = 60.0
"""How long the app waits for the window's answer before ending it."""
MAX_PAGE = 16_000_000


class PageWindowError(Exception):
    """The page window could not read the page."""


class PageWindow:
    def __init__(
        self,
        command: Callable[[], list[str]],
        storage: Path,
        log_file: Path,
        *,
        popen: Callable[..., Any] = subprocess.Popen,
        poll_seconds: float = 0.5,
        wait_seconds: float = WAIT_SECONDS,
        quit_seconds: float = 5.0,
    ) -> None:
        """``command`` starts the app with ``READ_PAGE_FLAG``."""
        self._command = command
        self._storage = storage
        self._log_file = log_file
        self._popen = popen
        self._poll = poll_seconds
        self._wait = wait_seconds
        self._quit = quit_seconds
        self._busy = threading.Lock()
        """Held while a window is open: one at a time."""
        self._closing = threading.Event()
        self._process: Any = None

    def read(self, url: str) -> str:
        """The page's HTML as the browser engine has it. Raises ``PageWindowError``."""
        with self._busy:
            if self._closing.is_set():
                raise PageWindowError("the app is closing")
            outcome = self._run(url)
        if outcome is None:
            raise PageWindowError("the app is closing" if self._closing.is_set() else f"no answer in {self._wait:g} s")
        if outcome.message is None:
            raise PageWindowError(f"the page window stopped (exit code {outcome.exit_code}, see {self._log_file.name})")
        if outcome.message.get("error"):
            raise PageWindowError(str(outcome.message["error"]))
        page = str(outcome.message.get("html", ""))
        logger.info("read %s in the page window (%d characters)", url, len(page))
        return page

    def close(self) -> None:
        """End the open window, if any, and refuse further reads."""
        self._closing.set()
        process = self._process
        if process is not None:
            end(process, 0, WHAT)

    def _run(self, url: str) -> Outcome | None:
        secret = secrets.token_urlsafe(32)
        with socket.create_server(("127.0.0.1", 0)) as server:
            server.settimeout(self._poll)
            config = {"port": server.getsockname()[1], "secret": secret, "storage": str(self._storage), "url": url}
            try:
                self._process = start(self._command(), READ_PAGE_ENV, config, self._log_file, self._popen)
            except OSError as ex:
                raise PageWindowError(f"could not start the page window: {ex}") from ex
            deadline = time.monotonic() + self._wait
            try:
                return listen(
                    server,
                    self._process,
                    secret,
                    lambda: self._closing.is_set() or time.monotonic() > deadline,
                    WHAT,
                    MAX_PAGE,
                )
            finally:
                end(self._process, self._quit, WHAT)  # the window closes itself once it has answered
                self._process = None


# ---------------------------------------------------------------- the window's own process

_CHALLENGE = """!!document.querySelector('iframe[src*="captcha-delivery"], iframe[src*="challenges.cloudflare"]')"""

CHALLENGED = f"(() => {_CHALLENGE})()"
"""Whether the page shows a bot wall's challenge (DataDome, Cloudflare) instead of itself."""

LOADED = f"""(() => location.href !== "about:blank" && document.readyState === "complete" && !{_CHALLENGE})()"""
"""Whether the page has loaded, with no challenge in front of it."""

HTML = "document.documentElement.outerHTML"


def run_reader() -> int:
    """Main of the copy started with ``READ_PAGE_FLAG``: read the page, send back its HTML or the error."""
    logging.basicConfig(level=logging.INFO, stream=sys.stderr, format="%(asctime)s [%(levelname)s] %(message)s")
    try:
        config = settings(READ_PAGE_ENV)
        port, secret = int(config["port"]), str(config["secret"])
        storage, url = str(config["storage"]), str(config["url"])
    except (KeyError, ValueError, TypeError) as ex:
        logger.error("started without the page window settings (%r); only the app starts this window", ex)
        return 2
    send = sender(port, secret)
    try:
        import webview  # only this process loads the browser engine

        window = webview.create_window("Bounty Board", url, hidden=True)
        webview.start(_read, (window, send), private_mode=False, storage_path=storage)
    except Exception as ex:  # any failure of the engine goes back to the app instead of dying here unseen
        logger.exception("page window failed")
        send({"error": f"{type(ex).__name__}: {ex}"})
        return 1
    return 0


def _read(window: Any, send: Callable[[dict[str, Any]], None]) -> None:
    """pywebview's worker thread: wait for the page, give its scripts a moment, send its HTML, close."""
    deadline = time.monotonic() + LOAD_SECONDS
    try:
        while time.monotonic() < deadline:
            time.sleep(TICK_SECONDS)
            if evaluate(window, LOADED) is True:
                time.sleep(SETTLE_SECONDS)
                page = evaluate(window, HTML)
                if isinstance(page, str):
                    send({"html": page})
                    return
        if evaluate(window, CHALLENGED) is True:
            send({"error": f"still behind the bot wall's challenge after {LOAD_SECONDS:g} s"})
        else:
            send({"error": f"not loaded after {LOAD_SECONDS:g} s"})
    finally:
        window.destroy()
