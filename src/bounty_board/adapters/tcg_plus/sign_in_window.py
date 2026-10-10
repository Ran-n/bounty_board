#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 01:54:49.093232
Revised: 2026/10/10 01:55:05.395459

``SignInWindow`` as a window of the app's own: the TCG+ site in a frameless
pywebview window (the Edge WebView2 engine that comes with Windows) under a
slim title bar in the app's colours, with a drag area and a close button.

The user signs in there as on the real site, Bandai Namco ID included: it is
the real site in a real browser engine. The app only adds its title bar,
turns down TCG+'s cookie banner (OneTrust "Reject All", banner never shown)
and reads the ``userToken`` TCG+ keeps in local storage, once a second, until
it appears.

The window keeps one profile (``storage``) so the site's 8 MB script comes
from the cache after the first time and the site's first-visit choices
(language, region, game) are asked only once. No session survives it: once
the token is read, every TCG+ local-storage entry except those choices
(``KEEP``) is removed and all cookies are deleted, Bandai Namco ID's
included, before the window closes; cookies are deleted again before each
window opens, so a half-finished sign-in can't carry over to the next player.

pywebview must own its process's main thread, which Flet already uses, so
the window runs in a second copy of the app started with
``--tcg-plus-sign-in`` (``run_window``). That copy takes no instance lock
and shows nothing else. It hands the token back over a socket on 127.0.0.1;
the port, a one-time secret, the profile folder and the window's look come
in the ``SIGN_IN_ENV`` environment variable, and anything that connects
without the secret is ignored. Errors come back the same way; the copy's own
log lines go to ``sign-in-window.log``. Tokens are never logged.
"""

import hmac
import html
import json
import logging
import os
import secrets
import socket
import subprocess
import sys
import threading
from collections.abc import Callable
from pathlib import Path
from typing import Any

from bounty_board.application.ports.store_entries import Area, SignInWindowError

logger = logging.getLogger("bounty_board.adapters.tcg_plus.sign_in_window")

SITE_URL = "https://www.bandai-tcg-plus.com/"
SITE_HOST = "www.bandai-tcg-plus.com"
TOKEN_KEY = "userToken"
KEEP = ("language", "countryCode", "gameTitleId", "tosVersion", "privacyPolicyVersion", "isAgreedPrivacyPolicy")
"""TCG+ local-storage entries kept between windows: the first-visit choices, no session."""
SIGN_IN_FLAG = "--tcg-plus-sign-in"
SIGN_IN_ENV = "BOUNTY_BOARD_SIGN_IN"
WINDOW_SIZE = (1000, 800)
BAR_HEIGHT = 36
READ_SECONDS = 1.0
"""How often the window looks for the token."""
MAX_MESSAGE = 64_000
NO_CONSOLE = getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000)

Look = dict[str, str]
"""The window's words and colours: ``title``, ``loading``, ``close``, ``bg``, ``fg``, ``dim``, ``line``."""


class AppSignInWindow:
    def __init__(
        self,
        command: Callable[[], list[str]],
        look: Callable[[], Look],
        storage: Path,
        log_file: Path,
        *,
        popen: Callable[..., Any] = subprocess.Popen,
        poll_seconds: float = 0.5,
        quit_seconds: float = 5.0,
    ) -> None:
        """``command`` starts the app with ``SIGN_IN_FLAG``; ``look`` is read when a window opens."""
        self._command = command
        self._look = look
        self._storage = storage
        self._log_file = log_file
        self._popen = popen
        self._poll = poll_seconds
        self._quit = quit_seconds
        self._busy = threading.Lock()
        """Held while a window is open: one at a time."""
        self._closing = threading.Event()
        self._process: Any = None

    def capture(self, over: Area | None = None) -> str | None:
        if not self._busy.acquire(blocking=False):
            raise SignInWindowError("a sign-in window is already open")
        try:
            self._closing.clear()
            secret = secrets.token_urlsafe(32)
            with socket.create_server(("127.0.0.1", 0)) as server:
                server.settimeout(self._poll)
                self._process = self._open(server.getsockname()[1], secret, over)
                try:
                    return self._wait(server, secret)
                finally:
                    _end(self._process, self._quit)  # after a sign-in the window clears the session, then closes
                    self._process = None
        finally:
            self._busy.release()

    def close(self) -> None:
        self._closing.set()
        process = self._process
        if process is not None:
            _end(process, 0)

    def _open(self, port: int, secret: str, over: Area | None) -> Any:
        config = {
            "port": port,
            "secret": secret,
            "storage": str(self._storage),
            "look": self._look(),
            "over": None if over is None else [over.left, over.top, over.width, over.height],
        }
        env = {**os.environ, SIGN_IN_ENV: json.dumps(config)}
        self._log_file.parent.mkdir(parents=True, exist_ok=True)
        try:
            with self._log_file.open("ab") as log:  # the window keeps its own handle
                process = self._popen(
                    self._command(), env=env, stdout=log, stderr=log, close_fds=True, creationflags=NO_CONSOLE
                )
        except OSError as ex:
            raise SignInWindowError(f"could not start the sign-in window: {ex}") from ex
        logger.info("TCG+ sign-in window opened")
        return process

    def _wait(self, server: socket.socket, secret: str) -> str | None:
        """The token the window sends; ``None`` when it closes first or ``close`` is called."""
        while not self._closing.is_set():
            code = self._process.poll()
            if code is not None:
                if self._closing.is_set():  # ended by close() meanwhile
                    break
                if code:
                    raise SignInWindowError(f"the sign-in window stopped (exit code {code}, see {self._log_file.name})")
                logger.info("TCG+ sign-in window closed before signing in")
                return None
            try:
                conn, _ = server.accept()
            except TimeoutError:
                continue
            message = _receive(conn)
            if message is None or not hmac.compare_digest(str(message.get("secret", "")), secret):
                logger.warning("ignored a connection to the TCG+ sign-in port without the window's secret")
                continue
            if message.get("error"):
                raise SignInWindowError(f"the sign-in window failed: {message['error']}")
            logger.info("TCG+ sign-in read from the window")
            return str(message.get("token", "")).strip() or None
        logger.info("TCG+ sign-in window closed by the app")
        return None


def _receive(conn: socket.socket) -> dict[str, Any] | None:
    with conn:
        conn.settimeout(5)
        data = b""
        try:
            while len(data) < MAX_MESSAGE and (chunk := conn.recv(4096)):
                data += chunk
            message = json.loads(data)
        except (OSError, ValueError) as ex:
            logger.warning("unreadable message on the TCG+ sign-in port: %r", ex)
            return None
    return message if isinstance(message, dict) else None


def _end(process: Any, grace: float) -> None:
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
        logger.error("could not end the TCG+ sign-in window: %s", ex)


# ---------------------------------------------------------------- the window's own process

READ = f"""(() => location.host === {json.dumps(SITE_HOST)} ? localStorage.getItem({json.dumps(TOKEN_KEY)}) : null)()"""

FORGET = f"""(() => {{
  const keep = new Set({json.dumps(list(KEEP))});
  for (const key of Object.keys(localStorage)) if (!keep.has(key)) localStorage.removeItem(key);
  sessionStorage.clear();
  return localStorage.getItem({json.dumps(TOKEN_KEY)}) === null ? "forgotten" : "kept";
}})()"""

CHROME_CSS = """
#bb-bar {{ position: fixed; inset: 0 0 auto 0; height: {h}px; z-index: 2147483647; display: flex;
  align-items: center; background: {bg}; color: {fg}; border-bottom: 1px solid {line};
  font: 600 13px "Segoe UI", system-ui, sans-serif; user-select: none; }}
#bb-bar .bb-title {{ flex: 1; padding-left: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }}
#bb-bar button {{ width: 46px; height: {h}px; border: 0; background: transparent; color: {fg};
  font: 14px "Segoe UI", system-ui, sans-serif; cursor: default; }}
#bb-bar button:hover {{ background: #c42b1c; color: #fff; }}
html {{ box-sizing: border-box !important; padding-top: {h}px !important; }}
#onetrust-consent-sdk {{ display: none !important; }}
"""
"""Title bar (``pywebview-drag-region`` makes it drag the window) and the hidden cookie banner."""

DRESS = """(() => {{
  if (!document.getElementById("bb-style")) {{
    const style = document.createElement("style");
    style.id = "bb-style";
    style.textContent = {css};
    (document.head || document.documentElement).appendChild(style);
  }}
  if (!document.getElementById("bb-bar") && document.body) {{
    const bar = document.createElement("div");
    bar.id = "bb-bar";
    bar.className = "pywebview-drag-region";
    const title = document.createElement("div");
    title.className = "bb-title pywebview-drag-region";
    title.textContent = {title};
    const close = document.createElement("button");
    close.textContent = "\\u2715";
    close.title = {close};
    close.onclick = () => window.pywebview.api.close();
    bar.append(title, close);
    document.body.appendChild(bar);
  }}
  const reject = () => {{
    try {{
      if (window.OneTrust && !OneTrust.IsAlertBoxClosed()) OneTrust.RejectAll();
    }} catch (e) {{
      console.warn("Bounty Board: could not turn the cookie banner down", e);
    }}
  }};
  reject();
  if (!window.bbRejecting) window.bbRejecting = setInterval(reject, 500);
}})()"""
"""Run on every page: add the title bar and keep turning the cookie banner down (OneTrust loads late)."""

LOADING = """<!doctype html><html><head><meta charset="utf-8"><style>
body {{ margin: 0; height: calc(100vh - {h}px); display: grid; place-items: center; background: {bg}; color: {dim};
  font: 14px "Segoe UI", system-ui, sans-serif; }}
</style></head><body>{loading}</body></html>"""


class _Api:
    """What the title bar's close button calls (``window.pywebview.api.close``)."""

    def __init__(self) -> None:
        self._window: Any = None
        """Private: pywebview walks every public attribute of the API object into the page."""

    def attach(self, window: Any) -> None:
        self._window = window

    def close(self) -> None:
        self._window.destroy()


def run_window() -> int:
    """Main of the copy started with ``SIGN_IN_FLAG``: show the window, send back the token or the error."""
    logging.basicConfig(level=logging.INFO, stream=sys.stderr, format="%(asctime)s [%(levelname)s] %(message)s")
    try:
        config = json.loads(os.environ.pop(SIGN_IN_ENV))
        port, secret, storage = int(config["port"]), str(config["secret"]), str(config["storage"])
        look: Look = {k: str(v) for k, v in config["look"].items()}
        over = Area(*map(int, config["over"])) if config.get("over") else None
    except (KeyError, ValueError, TypeError, AttributeError) as ex:
        logger.error("started without the sign-in settings (%r); only the app starts this window", ex)
        return 2
    send = _sender(port, secret)
    try:
        import webview  # only this process loads the browser engine

        api = _Api()
        screens = [Area(s.x, s.y, s.width, s.height) for s in webview.screens]
        x, y, width, height = place(WINDOW_SIZE, over, screens)
        window = webview.create_window(
            look["title"],
            html=LOADING.format(h=BAR_HEIGHT, **_escaped(look)),
            js_api=api,
            width=width,
            height=height,
            x=x,
            y=y,
            frameless=True,
            easy_drag=False,
            background_color=look["bg"],
        )
        api.attach(window)
        dress = _dress(look)
        window.events.loaded += lambda: _evaluate(window, dress)
        closed = threading.Event()
        window.events.closed += closed.set
        webview.start(_watch, (window, closed, send, dress), private_mode=False, storage_path=storage)
    except Exception as ex:  # any failure of the engine goes back to the app instead of dying here unseen
        logger.exception("sign-in window failed")
        send({"error": f"{type(ex).__name__}: {ex}"})
        return 1
    return 0


def place(size: tuple[int, int], over: Area | None, screens: list[Area]) -> tuple[int, int, int, int]:
    """Where the window goes: centred over the app on the monitor the app is on (else the primary one), shrunk
    to fit that monitor and kept inside it."""

    def holds(screen: Area, x: int, y: int) -> bool:
        return screen.left <= x < screen.left + screen.width and screen.top <= y < screen.top + screen.height

    centre = (over.left + over.width // 2, over.top + over.height // 2) if over else None
    screen = next((s for s in screens if centre and holds(s, *centre)), None)
    screen = screen or next((s for s in screens if holds(s, 0, 0)), None) or (screens[0] if screens else None)
    if screen is None:
        return 0, 0, *size
    width, height = min(size[0], screen.width), min(size[1], screen.height)
    cx, cy = centre or (screen.left + screen.width // 2, screen.top + screen.height // 2)
    x = min(max(cx - width // 2, screen.left), screen.left + screen.width - width)
    y = min(max(cy - height // 2, screen.top), screen.top + screen.height - height)
    return x, y, width, height


def _watch(window: Any, closed: threading.Event, send: Callable[[dict[str, Any]], None], dress: str) -> None:
    """pywebview's worker thread: start clean, open TCG+, read the token once a second until it appears."""
    window.clear_cookies()  # nothing of an earlier, unfinished sign-in
    _evaluate(window, dress)
    window.load_url(SITE_URL)
    while not closed.wait(READ_SECONDS):
        token = _evaluate(window, READ)
        if isinstance(token, str) and token.strip():
            _forget(window)
            send({"token": token.strip()})
            window.destroy()
            return


def _forget(window: Any, tries: int = 5) -> None:
    """Leave no session in the profile: TCG+'s entries but ``KEEP``, and every cookie."""
    window.clear_cookies()
    for _ in range(tries):
        if _evaluate(window, FORGET) == "forgotten":
            return
    logger.error("could not clear the TCG+ session from the sign-in window's profile")


def _evaluate(window: Any, script: str) -> Any:
    try:
        return window.evaluate_js(script)
    except Exception as ex:  # pages throw while navigating; the next tick tries again
        logger.debug("script not run yet: %r", ex)
        return None


def _dress(look: Look) -> str:
    css = CHROME_CSS.format(h=BAR_HEIGHT, **look)
    return DRESS.format(css=json.dumps(css), title=json.dumps(look["title"]), close=json.dumps(look["close"]))


def _escaped(look: Look) -> Look:
    return {k: html.escape(v) for k, v in look.items()}


def _sender(port: int, secret: str) -> Callable[[dict[str, Any]], None]:
    def send(message: dict[str, Any]) -> None:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=5) as conn:
                conn.sendall(json.dumps({"secret": secret, **message}).encode())
        except OSError as ex:
            logger.error("could not reach the app on port %d: %s", port, ex)

    return send
