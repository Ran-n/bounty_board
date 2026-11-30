#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 01:54:49.093232
Revised: 2026/11/15 00:17:38.691812

``SignInWindow`` as a window of the app's own: the TCG+ site in a frameless
pywebview window (the Edge WebView2 engine that comes with Windows) under a
slim title bar in the app's colours, with a drag area and a close button.

To sign in (``capture``), the user signs in there as on the real site, Bandai
Namco ID included: it is the real site in a real browser engine. The app only
adds its title bar, turns down TCG+'s cookie banner (OneTrust "Reject All",
banner never shown) and reads the ``userToken`` TCG+ keeps in local storage,
once a second, until it appears.

To do something on the site for a signed-in player (``visit``: cancelling an
entry TCG+ won't take from the app), the player's token goes into that local
storage before the page opens, so the site is signed in as them. The window
stays until the user closes it, and the token the site holds by then comes
back (the site may have renewed it). Every call the site makes to its API
that changes something (not a GET) is written to the window's log: method,
address, what it sent and the start of the answer, never a header, so the
calls TCG+ only takes from its own site can be copied.

The window keeps one profile (``storage``) so the site's 8 MB script comes
from the cache after the first time and the site's first-visit choices
(language, region, game) are asked only once. No session survives it: every
TCG+ local-storage entry except those choices (``KEEP``) is removed and all
cookies are deleted, Bandai Namco ID's included, before the window closes,
and again before each window opens (on a tiny page of the site,
``CLEAN_URL``, so no session is used before it is gone), so a half-finished
sign-in or a window ended early can't carry over to the next player.

The window runs in a second copy of the app started with
``--tcg-plus-sign-in`` (``run_window``; how, in ``windows.window_process``).
That copy takes no instance lock and shows nothing else. It hands the token
back over the socket; the profile folder, the window's look and, for a visit,
the token and page come in the ``SIGN_IN_ENV`` environment variable. Errors come back the same way; the
copy's own log lines go to ``sign-in-window.log``. Tokens are never logged.
"""

import html
import json
import logging
import secrets
import socket
import subprocess
import sys
import threading
from collections.abc import Callable
from pathlib import Path
from typing import Any
from urllib.parse import urlsplit

from bounty_board.adapters.windows.window_process import end, evaluate, listen, sender, settings, start
from bounty_board.application.ports.store_entries import Area, SignInWindowError

logger = logging.getLogger("bounty_board.adapters.tcg_plus.sign_in_window")

WHAT = "TCG+ window"

SITE_URL = "https://www.bandai-tcg-plus.com/"
SITE_HOST = "www.bandai-tcg-plus.com"
CLEAN_PATH = "/js/api_url.js"
CLEAN_URL = f"https://{SITE_HOST}{CLEAN_PATH}"
"""A few lines of the site's own script: a page of the site that runs none of it, to clear the session on."""
TOKEN_KEY = "userToken"
KEEP = ("language", "countryCode", "gameTitleId", "tosVersion", "privacyPolicyVersion", "isAgreedPrivacyPolicy")
"""TCG+ local-storage entries kept between windows: the first-visit choices, no session."""
SIGN_IN_FLAG = "--tcg-plus-sign-in"
SIGN_IN_ENV = "BOUNTY_BOARD_SIGN_IN"
WINDOW_SIZE = (1000, 800)
BAR_HEIGHT = 36
READ_SECONDS = 1.0
"""How often the window looks for the token."""

Look = dict[str, str]
"""The window's words and colours: ``title``, ``visit_title``, ``loading``, ``close``, ``bg``, ``fg``, ``dim``,
``line``."""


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
        token = self._show({}, over)
        if token is None:
            logger.info("TCG+ sign-in window closed before signing in")
        else:
            logger.info("TCG+ sign-in read from the window")
        return token

    def visit(self, token: str, url: str, over: Area | None = None) -> str | None:
        held = self._show({"visit": {"token": token, "url": url}}, over)
        logger.info("TCG+ window on %s closed", url)
        return held

    def _show(self, extra: dict[str, Any], over: Area | None) -> str | None:
        """Open a window with ``extra`` settings and wait for the token it sends; ``None`` when it sends none."""
        if not self._busy.acquire(blocking=False):
            raise SignInWindowError("a TCG+ window is already open")
        try:
            self._closing.clear()
            secret = secrets.token_urlsafe(32)
            with socket.create_server(("127.0.0.1", 0)) as server:
                server.settimeout(self._poll)
                self._process = self._open(server.getsockname()[1], secret, over, extra)
                try:
                    return self._wait(server, secret)
                finally:
                    end(self._process, self._quit, WHAT)  # the window clears the session, then closes
                    self._process = None
        finally:
            self._busy.release()

    def close(self) -> None:
        self._closing.set()
        process = self._process
        if process is not None:
            end(process, 0, WHAT)

    def _open(self, port: int, secret: str, over: Area | None, extra: dict[str, Any]) -> Any:
        config = {
            "port": port,
            "secret": secret,
            "storage": str(self._storage),
            "look": self._look(),
            "over": None if over is None else [over.left, over.top, over.width, over.height],
            **extra,
        }
        try:
            process = start(self._command(), SIGN_IN_ENV, config, self._log_file, self._popen)
        except OSError as ex:
            raise SignInWindowError(f"could not start the TCG+ window: {ex}") from ex
        logger.info("%s opened", "TCG+ visit window" if "visit" in extra else "TCG+ sign-in window")
        return process

    def _wait(self, server: socket.socket, secret: str) -> str | None:
        """The token the window sends; ``None`` when it closes without one or ``close`` is called."""
        outcome = listen(server, self._process, secret, self._closing.is_set, WHAT)
        if outcome is None:
            logger.info("TCG+ window closed by the app")
            return None
        if outcome.message is None:
            if outcome.exit_code:
                raise SignInWindowError(
                    f"the TCG+ window stopped (exit code {outcome.exit_code}, see {self._log_file.name})"
                )
            return None
        if outcome.message.get("error"):
            raise SignInWindowError(f"the TCG+ window failed: {outcome.message['error']}")
        return str(outcome.message.get("token") or "").strip() or None


# ---------------------------------------------------------------- the window's own process

READ = f"""(() => location.host === {json.dumps(SITE_HOST)} ? localStorage.getItem({json.dumps(TOKEN_KEY)}) : null)()"""

ON_CLEAN_PAGE = f"""(() => location.host === {json.dumps(SITE_HOST)} && location.pathname === {json.dumps(CLEAN_PATH)}
  && document.readyState === "complete")()"""
"""Whether the window is on ``CLEAN_URL``, loaded: where the site's local storage can be cleared or filled."""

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
body > pre {{ visibility: hidden; }}
"""
"""Title bar (``pywebview-drag-region`` makes it drag the window), the hidden cookie banner, and ``CLEAN_URL``'s
script text kept out of sight."""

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

RECORD = """(() => {
  if (!window.bbCalls) {
    window.bbCalls = [];
    const api = "api.bandai-tcg-plus.com";
    const open = XMLHttpRequest.prototype.open, send = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.open = function (method, url) {
      this.bbCall = { method: String(method).toUpperCase(), url: String(url) };
      return open.apply(this, arguments);
    };
    XMLHttpRequest.prototype.send = function (body) {
      const call = this.bbCall;
      if (call && call.method !== "GET" && call.url.includes(api)) {
        this.addEventListener("loadend", () => {
          call.status = this.status;
          window.bbCalls.push(call);
        });
      }
      return send.apply(this, arguments);
    };
    const fetched = window.fetch;
    window.fetch = function (input, init) {
      const method = String((init && init.method) || "GET").toUpperCase(), url = String(input.url || input);
      const done = fetched.apply(this, arguments);
      if (method !== "GET" && url.includes(api)) {
        const call = { method, url };
        done.then((r) => {
          call.status = r.status;
          window.bbCalls.push(call);
        }, () => { call.status = 0; window.bbCalls.push(call); });
      }
      return done;
    };
  }
  return JSON.stringify(window.bbCalls.splice(0));
})()"""
"""Watch the site's own API calls that change something (XHR and fetch); each run hands over, as JSON, those
made since the last. Only method, URL and status are kept: bodies and headers can carry tokens and personal data."""

SIGNED_IN_AS = """(() => {{
  localStorage.setItem({key}, {token});
  return localStorage.getItem({key}) === {token} ? "signed in" : "not signed in";
}})()"""
"""Put a player's token where the site looks for its session, on ``CLEAN_URL``, before the page opens."""

LOADING = """<!doctype html><html><head><meta charset="utf-8"><style>
body {{ margin: 0; height: calc(100vh - {h}px); display: grid; place-items: center; background: {bg}; color: {dim};
  font: 14px "Segoe UI", system-ui, sans-serif; }}
</style></head><body>{loading}</body></html>"""


class _Api:
    """What the title bar's close button calls (``window.pywebview.api.close``)."""

    def __init__(self) -> None:
        self._on_close: Callable[[], None] | None = None
        """Private: pywebview walks every public attribute of the API object into the page."""

    def attach(self, on_close: Callable[[], None]) -> None:
        self._on_close = on_close

    def close(self) -> None:
        if self._on_close is not None:
            self._on_close()


def run_window() -> int:
    """Main of the copy started with ``SIGN_IN_FLAG``: show the window, send back the token or the error."""
    logging.basicConfig(level=logging.INFO, stream=sys.stderr, format="%(asctime)s [%(levelname)s] %(message)s")
    try:
        config = settings(SIGN_IN_ENV)
        port, secret, storage = int(config["port"]), str(config["secret"]), str(config["storage"])
        look: Look = {k: str(v) for k, v in config["look"].items()}
        over = Area(*map(int, config["over"])) if config.get("over") else None
        visit = (str(config["visit"]["token"]), str(config["visit"]["url"])) if config.get("visit") else None
    except (KeyError, ValueError, TypeError, AttributeError) as ex:
        logger.error("started without the sign-in settings (%r); only the app starts this window", ex)
        return 2
    send = sender(port, secret)
    try:
        import webview  # only this process loads the browser engine

        api = _Api()
        screens = [Area(s.x, s.y, s.width, s.height) for s in webview.screens]
        x, y, width, height = place(WINDOW_SIZE, over, screens)
        # pywebview types create_window as ``Window | None``: None only when an ``initialized`` handler cancels, and
        # this code registers none, so the window is never None here. Any at this boundary keeps that claim out of
        # every line below.
        window: Any = webview.create_window(
            look["visit_title"] if visit else look["title"],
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
        dress = _dress(look)
        window.events.loaded += lambda: evaluate(window, dress)
        closed, asked = threading.Event(), threading.Event()
        window.events.closed += closed.set
        window.events.closed += asked.set  # wakes the worker at once
        window.events.closing += _ask_first(asked)  # Alt+F4 and the taskbar close like the title bar's button
        api.attach(asked.set)  # the window clears the session before it closes
        if visit is None:
            webview.start(_watch, (window, closed, asked, send, dress), private_mode=False, storage_path=storage)
            return 0
        held = {"token": visit[0]}
        webview.start(_visit, (window, closed, asked, held, dress, *visit), private_mode=False, storage_path=storage)
    except Exception as ex:  # any failure of the engine goes back to the app instead of dying here unseen
        logger.exception("TCG+ window failed")
        send({"error": f"{type(ex).__name__}: {ex}"})
        return 1
    send(held)  # also when the window was closed some other way than its close button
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


def _ask_first(asked: threading.Event) -> Callable[[], bool]:
    """Handler for the window's ``closing`` event: the first try to close only asks (and is refused), so the
    worker clears the session before the window goes; the worker's own close, which follows, passes."""

    def closing() -> bool:
        if asked.is_set():
            return True
        asked.set()
        return False

    return closing


def _leave(window: Any, asked: threading.Event) -> None:
    """Close the window from the worker: marked as asked for, so ``_ask_first`` lets it through."""
    asked.set()
    window.destroy()


def _watch(
    window: Any,
    closed: threading.Event,
    asked: threading.Event,
    send: Callable[[dict[str, Any]], None],
    dress: str,
) -> None:
    """pywebview's worker thread: start clean, open TCG+, read the token once a second until it appears; asked
    to close meanwhile (the title bar's button, Alt+F4), it leaves no session behind first."""
    try:
        if not _start_clean(window, closed, dress):
            return
    except _LeftoverSession as ex:
        send({"error": str(ex)})
        _leave(window, asked)
        return
    window.load_url(SITE_URL)
    while True:
        asked.wait(READ_SECONDS)
        if closed.is_set():
            return
        if asked.is_set():
            _forget(window)
            _leave(window, asked)
            return
        token = evaluate(window, READ)
        if isinstance(token, str) and token.strip():
            _forget(window)
            send({"token": token.strip()})
            _leave(window, asked)
            return


def _visit(
    window: Any,
    closed: threading.Event,
    asked: threading.Event,
    held: dict[str, str],
    dress: str,
    token: str,
    url: str,
) -> None:
    """pywebview's worker thread: start clean, sign the site in with ``token``, open ``url``, and keep the token
    the site holds in ``held`` (TCG+ may renew it) until the user closes the window; an ``error`` there when the
    window can't start clean."""
    try:
        if not _start_clean(window, closed, dress):
            return
    except _LeftoverSession as ex:
        held["error"] = str(ex)
        _leave(window, asked)
        return
    signed = evaluate(window, SIGNED_IN_AS.format(key=json.dumps(TOKEN_KEY), token=json.dumps(token)))
    if signed != "signed in":
        logger.error("could not sign the TCG+ window in (%r); the page opens signed out", signed)
    window.load_url(url)
    while True:
        asked.wait(READ_SECONDS)
        if closed.is_set():
            return
        current = evaluate(window, READ)
        if isinstance(current, str) and current.strip():
            held["token"] = current.strip()
        _log_calls(evaluate(window, RECORD))
        if asked.is_set():
            _forget(window)
            _leave(window, asked)
            return


class _LeftoverSession(Exception):
    """An earlier window's TCG+ session would not clear: going on could sign the wrong player in."""

    def __init__(self) -> None:
        super().__init__("could not clear an earlier TCG+ session from the window's profile")


def _log_calls(recorded: Any) -> None:
    """Write the site's API calls ``RECORD`` handed over to the window's log."""
    if not isinstance(recorded, str):
        return
    try:
        calls = json.loads(recorded)
    except ValueError:
        logger.warning("unreadable record of the TCG+ site's calls: %.200s", recorded)
        return
    for call in calls if isinstance(calls, list) else []:
        if isinstance(call, dict):
            logger.info(
                "TCG+ site called %s %s: HTTP %s",
                call.get("method"),
                urlsplit(str(call.get("url"))).path,  # no query string: it can carry tokens
                call.get("status"),
            )


def _start_clean(window: Any, closed: threading.Event, dress: str) -> bool:
    """Open ``CLEAN_URL`` and clear any session an earlier window left; ``False`` when closed first.

    Raises ``_LeftoverSession`` when that session stays.
    """
    evaluate(window, dress)
    window.load_url(CLEAN_URL)
    while not closed.wait(READ_SECONDS):
        if evaluate(window, ON_CLEAN_PAGE) is True:
            if not _forget(window):
                raise _LeftoverSession()
            return True
    return False


def _forget(window: Any, tries: int = 5) -> bool:
    """Leave no session in the profile: TCG+'s entries but ``KEEP``, and every cookie; ``False`` when the
    session stayed."""
    window.clear_cookies()
    for _ in range(tries):
        if evaluate(window, FORGET) == "forgotten":
            return True
    logger.error("could not clear the TCG+ session from the TCG+ window's profile")
    return False


def _dress(look: Look) -> str:
    css = CHROME_CSS.format(h=BAR_HEIGHT, **look)
    return DRESS.format(css=json.dumps(css), title=json.dumps(look["title"]), close=json.dumps(look["close"]))


def _escaped(look: Look) -> Look:
    return {k: html.escape(v) for k, v in look.items()}
