#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 01:54:49.246602
Revised: 2026/10/19 17:03:32.732602

The TCG+ sign-in window: the app's side of it (starting the window's
process, the one-time secret, what comes back on the socket, closing) with a
fake process; where the window goes and the script it adds to pages; and the
window's own loop (start clean, read the token, clear the session) against a
fake pywebview window. A real window needs WebView2 and a screen, so none is
opened here.
"""

import json
import socket
import subprocess
import threading
from pathlib import Path

import pytest

from bounty_board.adapters.tcg_plus import sign_in_window
from bounty_board.adapters.tcg_plus.sign_in_window import (
    KEEP,
    SIGN_IN_ENV,
    AppSignInWindow,
    _dress,
    place,
)
from bounty_board.application.ports.store_entries import Area, SignInWindowError

LOOK = {
    "title": 'Bounty Board – "TCG+" sign-in',
    "loading": "Loading…",
    "close": "Close",
    "bg": "#32302f",
    "fg": "#ebdbb2",
    "dim": "#a89984",
    "line": "#504945",
}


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
    """Stands in for ``Popen``: records the start, then plays ``script`` against the app's socket."""

    def __init__(self, script=None) -> None:
        self.script = script
        self.process = FakeProcess()
        self.config: dict = {}
        self.args: list[str] = []

    def __call__(self, args, env, **kwargs):
        self.args = args
        self.config = json.loads(env[SIGN_IN_ENV])
        if self.script is not None:
            threading.Thread(target=self.script, args=(self,), daemon=True).start()
        return self.process

    def send(self, message: dict, secret: str | None = None) -> None:
        with socket.create_connection(("127.0.0.1", self.config["port"]), timeout=5) as conn:
            conn.sendall(json.dumps({"secret": secret or self.config["secret"], **message}).encode())


def _window(tmp_path: Path, starter: FakeStarter) -> AppSignInWindow:
    return AppSignInWindow(
        lambda: ["app.exe", "--tcg-plus-sign-in"],
        lambda: LOOK,
        tmp_path / "profile",
        tmp_path / "logs" / "sign-in-window.log",
        popen=starter,
        poll_seconds=0.02,
        quit_seconds=0.5,
    )


def _signs_in(starter: FakeStarter) -> None:
    starter.send({"token": " the-token \n"})
    starter.process.end(0)


# ---------------------------------------------------------------- the app's side


def test_the_token_comes_back_and_the_window_closes(tmp_path):
    starter = FakeStarter(_signs_in)
    over = Area(10, 20, 1200, 900)
    assert _window(tmp_path, starter).capture(over) == "the-token"
    assert starter.args == ["app.exe", "--tcg-plus-sign-in"]
    assert starter.config["look"] == LOOK and starter.config["over"] == [10, 20, 1200, 900]
    assert starter.config["storage"] == str(tmp_path / "profile") and len(starter.config["secret"]) >= 32
    assert starter.process.exit_code == 0 and not starter.process.killed
    assert (tmp_path / "logs" / "sign-in-window.log").exists()


def test_each_window_gets_a_new_secret(tmp_path):
    first, second = FakeStarter(_signs_in), FakeStarter(_signs_in)
    _window(tmp_path, first).capture()
    _window(tmp_path, second).capture()
    assert first.config["secret"] != second.config["secret"]
    assert first.config["over"] is None


def test_a_message_without_the_secret_is_ignored(tmp_path, caplog):
    def script(starter):
        starter.send({"token": "planted"}, secret="guess")
        starter.send({"token": "real"})

    assert _window(tmp_path, FakeStarter(script)).capture() == "real"
    assert "without the window's secret" in caplog.text and "planted" not in caplog.text


def test_garbage_on_the_port_is_ignored(tmp_path, caplog):
    def script(starter):
        with socket.create_connection(("127.0.0.1", starter.config["port"]), timeout=5) as conn:
            conn.sendall(b"not json")
        starter.send({"token": "real"})

    assert _window(tmp_path, FakeStarter(script)).capture() == "real"
    assert "unreadable message" in caplog.text


def test_closed_before_signing_in(tmp_path):
    starter = FakeStarter(lambda s: s.process.end(0))
    assert _window(tmp_path, starter).capture() is None


def test_a_window_that_crashes_says_so(tmp_path):
    starter = FakeStarter(lambda s: s.process.end(3))
    with pytest.raises(SignInWindowError, match="exit code 3, see sign-in-window.log"):
        _window(tmp_path, starter).capture()


def test_an_engine_failure_comes_back_as_an_error(tmp_path):
    starter = FakeStarter(lambda s: s.send({"error": "WebView2 missing"}))
    with pytest.raises(SignInWindowError, match="WebView2 missing"):
        _window(tmp_path, starter).capture()
    assert starter.process.killed  # it didn't close by itself, so it was ended


def test_a_window_that_will_not_start(tmp_path):
    def broken(*args, **kwargs):
        raise OSError("not found")

    window = AppSignInWindow(lambda: ["x"], lambda: LOOK, tmp_path, tmp_path / "w.log", popen=broken)
    with pytest.raises(SignInWindowError, match="not found"):
        window.capture()
    with pytest.raises(SignInWindowError):  # and the next try starts afresh
        window.capture()


def test_close_ends_the_open_window(tmp_path):
    starter = FakeStarter()
    window = _window(tmp_path, starter)
    result = {}
    worker = threading.Thread(target=lambda: result.setdefault("token", window.capture()))
    worker.start()
    while not starter.config:
        threading.Event().wait(0.01)
    window.close()
    worker.join(5)
    assert result == {"token": None} and starter.process.killed


def test_close_with_no_window_is_harmless(tmp_path):
    _window(tmp_path, FakeStarter()).close()


def test_one_window_at_a_time(tmp_path):
    starter = FakeStarter()
    window = _window(tmp_path, starter)
    worker = threading.Thread(target=window.capture)
    worker.start()
    while not starter.config:
        threading.Event().wait(0.01)
    with pytest.raises(SignInWindowError, match="already open"):
        window.capture()
    window.close()
    worker.join(5)


# ---------------------------------------------------------------- where it goes

PRIMARY = Area(0, 0, 2560, 1440)
LEFT = Area(-2560, 0, 2560, 1440)
SMALL = Area(2560, 0, 800, 600)


def test_centred_over_the_app():
    assert place((1000, 800), Area(200, 100, 1200, 900), [PRIMARY]) == (300, 150, 1000, 800)


def test_on_the_monitor_the_app_is_on():
    x, y, _, _ = place((1000, 800), Area(-2000, 200, 1200, 900), [LEFT, PRIMARY])
    assert (x, y) == (-1900, 250)


def test_kept_inside_the_monitor():
    assert place((1000, 800), Area(2000, 1000, 600, 400), [PRIMARY]) == (1560, 640, 1000, 800)


def test_shrunk_to_a_small_monitor():
    assert place((1000, 800), Area(2600, 50, 300, 300), [PRIMARY, SMALL]) == (2560, 0, 800, 600)


def test_without_the_app_it_goes_on_the_primary_monitor():
    portrait = Area(4000, -1362, 1234, 2194)  # listed first, as Windows may
    assert place((1000, 800), None, [portrait, LEFT, PRIMARY]) == (780, 320, 1000, 800)


def test_with_no_monitors_known():
    assert place((1000, 800), None, []) == (0, 0, 1000, 800)


# ---------------------------------------------------------------- the page script


def test_the_title_bar_script_carries_the_look_safely():
    script = _dress(LOOK)
    assert json.dumps(LOOK["title"]) in script  # quotes in the title can't break out of the string
    assert "pywebview-drag-region" in script and "window.pywebview.api.close()" in script
    assert "#onetrust-consent-sdk { display: none !important; }" in json.loads(_css_literal(script))
    assert "OneTrust.RejectAll()" in script and "#32302f" in script


def test_only_the_first_visit_choices_are_kept():
    assert "userToken" not in KEEP and {"language", "countryCode", "gameTitleId"} <= set(KEEP)


def _css_literal(script: str) -> str:
    start = script.index('style.textContent = "') + len("style.textContent = ")
    end = script.index(";\n", start)
    return script[start:end]


# ---------------------------------------------------------------- the window's own process


class FakeWebView:
    """A pywebview window: ``tokens`` are what each token read finds; ``forget`` answers clearing the session."""

    def __init__(self, tokens, forget="forgotten") -> None:
        self.tokens = list(tokens)
        self.forget = forget
        self.calls: list[str] = []

    def evaluate_js(self, script: str):
        if script == sign_in_window.READ:
            self.calls.append("read")
            value = self.tokens.pop(0) if self.tokens else None
            if isinstance(value, Exception):
                raise value
            return value
        if script == sign_in_window.FORGET:
            self.calls.append("forget")
            return self.forget
        self.calls.append("dress")
        return None

    def clear_cookies(self) -> None:
        self.calls.append("cookies")

    def load_url(self, url: str) -> None:
        self.calls.append(f"load {url}")

    def destroy(self) -> None:
        self.calls.append("destroy")


@pytest.fixture
def quick(monkeypatch):
    monkeypatch.setattr(sign_in_window, "READ_SECONDS", 0.01)


def test_the_window_starts_clean_then_sends_the_token_once_the_session_is_gone(quick):
    view, sent = FakeWebView([None, RuntimeError("navigating"), " tok "]), []
    sign_in_window._watch(view, threading.Event(), sent.append, "dress")
    assert view.calls[:3] == ["cookies", "dress", f"load {sign_in_window.SITE_URL}"]
    assert view.calls[3:] == ["read", "read", "read", "cookies", "forget", "destroy"]
    assert sent == [{"token": "tok"}]


def test_the_window_stops_reading_once_closed(quick):
    closed = threading.Event()
    closed.set()
    view, sent = FakeWebView(["tok"]), []
    sign_in_window._watch(view, closed, sent.append, "dress")
    assert "read" not in view.calls and sent == []


def test_a_session_that_will_not_clear_is_logged(quick, caplog):
    view, sent = FakeWebView(["tok"], forget="kept"), []
    sign_in_window._watch(view, threading.Event(), sent.append, "dress")
    assert view.calls.count("forget") == 5 and "could not clear the TCG+ session" in caplog.text
    assert sent == [{"token": "tok"}]  # the player is still signed in; the leftover is in the log


def test_the_window_needs_the_app_to_start_it(monkeypatch):
    monkeypatch.delenv(SIGN_IN_ENV, raising=False)
    assert sign_in_window.run_window() == 2


def test_the_window_reports_back_to_the_app():
    with socket.create_server(("127.0.0.1", 0)) as server:
        server.settimeout(5)
        send = sign_in_window._sender(server.getsockname()[1], "s3cret")
        threading.Thread(target=send, args=({"token": "tok"},), daemon=True).start()
        conn, _ = server.accept()
        assert sign_in_window._receive(conn) == {"secret": "s3cret", "token": "tok"}


def test_an_app_that_is_gone_is_logged(caplog):
    with socket.create_server(("127.0.0.1", 0)) as server:
        port = server.getsockname()[1]
    sign_in_window._sender(port, "x")({"token": "tok"})
    assert "could not reach the app" in caplog.text and "tok" not in caplog.text


class _Events:
    def __init__(self) -> None:
        self.handlers: list = []

    def __iadd__(self, handler):
        self.handlers.append(handler)
        return self


class _FakeEngine:
    """Stands in for the ``webview`` module: one screen, windows recorded, ``start`` recorded or failing."""

    def __init__(self, error: Exception | None = None) -> None:
        self.screens = [type("Screen", (), {"x": 0, "y": 0, "width": 1920, "height": 1080})()]
        self.error = error
        self.created: dict = {}
        self.started: tuple = ()
        self.window = None

    def create_window(self, title, **options):
        self.created = {"title": title, **options}
        self.window = type("Window", (), {})()
        self.window.events = type("WindowEvents", (), {"loaded": _Events(), "closed": _Events()})()
        self.window.destroyed = False
        self.window.destroy = lambda: setattr(self.window, "destroyed", True)
        return self.window

    def start(self, func, args, **options):
        if self.error is not None:
            raise self.error
        self.started = (func, args, options)


ESCAPED_LOOK = {
    "title": "Sign <in>",
    "loading": "Loading <b>",
    "close": "Close",
    "bg": "#111",
    "fg": "#eee",
    "dim": "#999",
    "line": "#333",
}


def _run_window(monkeypatch, engine: _FakeEngine, over=(100, 50, 1200, 900)):
    import sys

    sent: list = []
    monkeypatch.setitem(sys.modules, "webview", engine)
    monkeypatch.setattr(sign_in_window, "_sender", lambda port, secret: sent.append)
    config = {
        "port": 5000,
        "secret": "s",
        "storage": "C:/profile",
        "look": ESCAPED_LOOK,
        "over": list(over) if over else None,
    }
    monkeypatch.setenv(SIGN_IN_ENV, json.dumps(config))
    return sign_in_window.run_window(), sent


def test_the_window_process_opens_the_window_over_the_app(monkeypatch):
    engine = _FakeEngine()
    code, sent = _run_window(monkeypatch, engine)
    assert code == 0 and sent == []
    created = engine.created
    assert created["title"] == "Sign <in>" and created["frameless"] and created["background_color"] == "#111"
    assert "Loading &lt;b&gt;" in created["html"] and "<b>" not in created["html"]  # page text is escaped
    assert (created["x"], created["y"]) == sign_in_window.place(
        sign_in_window.WINDOW_SIZE, Area(100, 50, 1200, 900), [Area(0, 0, 1920, 1080)]
    )[:2]
    func, args, options = engine.started
    assert func is sign_in_window._watch and args[0] is engine.window
    assert options == {"private_mode": False, "storage_path": "C:/profile"}
    assert engine.window.events.loaded.handlers and engine.window.events.closed.handlers
    created["js_api"].close()  # the title bar's close button
    assert engine.window.destroyed
    assert SIGN_IN_ENV not in __import__("os").environ  # the secret doesn't linger in the environment


def test_the_window_process_without_the_app_position(monkeypatch):
    engine = _FakeEngine()
    code, _ = _run_window(monkeypatch, engine, over=None)
    assert code == 0 and engine.created["x"] >= 0


def test_an_engine_failure_is_sent_back_to_the_app(monkeypatch, caplog):
    code, sent = _run_window(monkeypatch, _FakeEngine(error=RuntimeError("no WebView2")))
    assert code == 1 and sent == [{"error": "RuntimeError: no WebView2"}]
    assert "sign-in window failed" in caplog.text


def test_a_window_that_will_not_end_is_logged(caplog):
    class Stuck:
        def wait(self, timeout):
            raise subprocess.TimeoutExpired("window", timeout)

        def kill(self):
            raise OSError("access denied")

    sign_in_window._end(Stuck(), 0.01)
    assert "could not end the TCG+ sign-in window: access denied" in caplog.text
