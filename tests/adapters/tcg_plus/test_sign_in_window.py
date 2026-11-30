#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 01:54:49.246602
Revised: 2026/11/15 00:18:06.966789

The TCG+ window: the app's side of it (starting the window's process, the
one-time secret, what comes back on the socket, closing; signing in and
visiting a page signed in) with a fake process; where the window goes and the
script it adds to pages; and the window's own loops (start clean, read the
token, sign the site in for a visit, clear the session) against a fake
pywebview window. A real window needs WebView2 and a screen, so none is
opened here.
"""

import json
import logging
import socket
import threading
from functools import partial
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
from tests.adapters.windows.process_fakes import FakeStarter as _FakeStarter

FakeStarter = partial(_FakeStarter, SIGN_IN_ENV)

LOOK = {
    "title": 'Bounty Board – "TCG+" sign-in',
    "visit_title": "Bounty Board – cancel on TCG+",
    "loading": "Loading…",
    "close": "Close",
    "bg": "#32302f",
    "fg": "#ebdbb2",
    "dim": "#a89984",
    "line": "#504945",
}


def _window(tmp_path: Path, starter: _FakeStarter) -> AppSignInWindow:
    return AppSignInWindow(
        lambda: ["app.exe", "--tcg-plus-sign-in"],
        lambda: LOOK,
        tmp_path / "profile",
        tmp_path / "logs" / "sign-in-window.log",
        popen=starter,
        poll_seconds=0.02,
        quit_seconds=0.5,
    )


def _signs_in(starter: _FakeStarter) -> None:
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
    starter.wait_started()
    window.close()
    worker.join(5)
    assert result == {"token": None} and starter.process.killed


def test_close_with_no_window_is_harmless(tmp_path):
    _window(tmp_path, FakeStarter()).close()


def test_a_visit_opens_the_page_signed_in_and_brings_back_the_sessions_token(tmp_path):
    starter = FakeStarter(lambda s: (s.send({"token": "renewed"}), s.process.end(0)))
    over = Area(10, 20, 1200, 900)
    assert _window(tmp_path, starter).visit("tok", "https://www.bandai-tcg-plus.com/event/5", over) == "renewed"
    assert starter.config["visit"] == {"token": "tok", "url": "https://www.bandai-tcg-plus.com/event/5"}
    assert starter.config["over"] == [10, 20, 1200, 900] and starter.config["look"] == LOOK


def test_a_visit_ended_by_the_app_brings_back_nothing(tmp_path):
    starter = FakeStarter()
    window = _window(tmp_path, starter)
    result = {}
    worker = threading.Thread(target=lambda: result.setdefault("token", window.visit("tok", "https://x")))
    worker.start()
    starter.wait_started()
    window.close()
    worker.join(5)
    assert result == {"token": None} and starter.process.killed


def test_a_visit_that_fails_says_so(tmp_path):
    starter = FakeStarter(lambda s: s.send({"error": "WebView2 missing"}))
    with pytest.raises(SignInWindowError, match="WebView2 missing"):
        _window(tmp_path, starter).visit("tok", "https://x")


def test_a_visit_shares_the_one_window_with_signing_in(tmp_path):
    starter = FakeStarter()
    window = _window(tmp_path, starter)
    worker = threading.Thread(target=window.capture)
    worker.start()
    starter.wait_started()
    with pytest.raises(SignInWindowError, match="already open"):
        window.visit("tok", "https://x")
    window.close()
    worker.join(5)


def test_one_window_at_a_time(tmp_path):
    starter = FakeStarter()
    window = _window(tmp_path, starter)
    worker = threading.Thread(target=window.capture)
    worker.start()
    starter.wait_started()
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
    """A pywebview window: ``tokens`` are what each token read finds; ``forget`` answers clearing the session
    (one answer, or a list of them in turn);
    ``clean`` is what each look for the clean page finds (then it is there); ``sign_in`` answers signing in;
    ``on_read`` runs before each token read."""

    def __init__(self, tokens, forget="forgotten", clean=(True,), sign_in="signed in", on_read=None) -> None:
        self.tokens = list(tokens)
        self.forget = forget
        self.clean = list(clean)
        self.sign_in = sign_in
        self.on_read = on_read
        self.recorded: list = []
        """What each look at the site's calls finds."""
        self.calls: list[str] = []

    def evaluate_js(self, script: str):
        if script == sign_in_window.RECORD:
            self.calls.append("record")
            return self.recorded.pop(0) if self.recorded else "[]"
        if script == sign_in_window.ON_CLEAN_PAGE:
            self.calls.append("clean?")
            return self.clean.pop(0) if self.clean else True
        if "localStorage.setItem(" in script:
            self.calls.append("sign in")
            return self.sign_in
        if script == sign_in_window.READ:
            if self.on_read is not None:
                self.on_read()
            self.calls.append("read")
            value = self.tokens.pop(0) if self.tokens else None
            if isinstance(value, Exception):
                raise value
            return value
        if script == sign_in_window.FORGET:
            self.calls.append("forget")
            return self.forget.pop(0) if isinstance(self.forget, list) else self.forget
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


CLEAN_START = ["dress", f"load {sign_in_window.CLEAN_URL}", "clean?", "clean?", "cookies", "forget"]
"""Every window first clears any session left on the clean page, once that page is there."""


def test_the_window_starts_clean_then_sends_the_token_once_the_session_is_gone(quick):
    view, sent = FakeWebView([None, RuntimeError("navigating"), " tok "], clean=(None, True)), []
    sign_in_window._watch(view, threading.Event(), threading.Event(), sent.append, "dress")
    assert view.calls[:7] == [*CLEAN_START, f"load {sign_in_window.SITE_URL}"]
    assert view.calls[7:] == ["read", "read", "read", "cookies", "forget", "destroy"]
    assert sent == [{"token": "tok"}]


def test_the_window_stops_reading_once_closed(quick):
    closed = threading.Event()
    closed.set()
    view, sent = FakeWebView(["tok"]), []
    sign_in_window._watch(view, closed, threading.Event(), sent.append, "dress")
    assert "read" not in view.calls and "forget" not in view.calls and sent == []


def test_the_clean_page_is_on_the_site():
    assert sign_in_window.CLEAN_URL.startswith(sign_in_window.SITE_URL)
    assert sign_in_window.CLEAN_PATH in sign_in_window.ON_CLEAN_PAGE
    assert sign_in_window.SITE_HOST in sign_in_window.ON_CLEAN_PAGE


def test_a_visit_signs_the_site_in_then_opens_the_page_and_keeps_the_renewed_token(quick):
    asked, held = threading.Event(), {"token": "tok"}
    view = FakeWebView(["tok", "renewed", None], clean=(None, True), on_read=lambda: view.tokens or asked.set())
    sign_in_window._visit(view, threading.Event(), asked, held, "dress", "tok", "https://x/event/5")
    assert view.calls[:8] == [*CLEAN_START, "sign in", "load https://x/event/5"]
    assert view.calls[8:] == ["read", "record"] * 4 + ["cookies", "forget", "destroy"]  # no session left behind
    assert held == {"token": "renewed"}


def test_a_visit_logs_the_sites_own_calls_that_change_something(quick, caplog):
    asked = threading.Event()
    call = {
        "method": "DELETE",
        "url": "https://api.bandai-tcg-plus.com/api/user/x",
        "status": 200,
    }
    view = FakeWebView([], on_read=lambda: view.recorded or asked.set())
    view.recorded = [json.dumps([call]), "not json", None]
    with caplog.at_level(logging.INFO, logger="bounty_board.adapters.tcg_plus.sign_in_window"):
        sign_in_window._visit(view, threading.Event(), asked, {"token": "tok"}, "dress", "tok", "https://x")
    assert "TCG+ site called DELETE /api/user/x: HTTP 200" in caplog.text
    assert "unreadable record of the TCG+ site's calls: not json" in caplog.text


@pytest.mark.regression
def test_the_call_log_leaves_out_bodies_answers_and_query_strings(quick, caplog):
    """The log used to carry the URL with its query, the request body and 500 characters of the answer."""
    asked = threading.Event()
    call = {
        "method": "POST",
        "url": "https://api.bandai-tcg-plus.com/api/q?token=SECRET",
        "body": "ANSWER-TO-QUESTIONNAIRE",
        "status": 201,
        "answer": "PERSONAL-DATA",
    }
    view = FakeWebView([], on_read=lambda: view.recorded or asked.set())
    view.recorded = [json.dumps([call])]
    with caplog.at_level(logging.DEBUG, logger="bounty_board.adapters.tcg_plus.sign_in_window"):
        sign_in_window._visit(view, threading.Event(), asked, {"token": "tok"}, "dress", "tok", "https://x")
    assert "TCG+ site called POST /api/q: HTTP 201" in caplog.text
    assert "SECRET" not in caplog.text and "PERSONAL-DATA" not in caplog.text and "ANSWER-TO" not in caplog.text


def test_the_call_record_keeps_no_headers_bodies_or_answers_and_skips_reads():
    script = sign_in_window.RECORD
    assert "setRequestHeader" not in script and "headers" not in script
    assert "responseText" not in script and ".text()" not in script and "body" not in script.replace("(body)", "")
    assert 'call.method !== "GET"' in script and 'method !== "GET"' in script and "api.bandai-tcg-plus.com" in script


def test_a_visit_closed_some_other_way_keeps_the_last_token_seen(quick):
    closed, held = threading.Event(), {"token": "tok"}
    view = FakeWebView(["renewed"], on_read=lambda: view.tokens or closed.set())
    sign_in_window._visit(view, closed, threading.Event(), held, "dress", "tok", "https://x")
    assert held == {"token": "renewed"} and "destroy" not in view.calls


def test_a_visit_closed_before_the_clean_page_opens_nothing(quick):
    closed = threading.Event()
    closed.set()
    view = FakeWebView([])
    sign_in_window._visit(view, closed, threading.Event(), {"token": "tok"}, "dress", "tok", "https://x")
    assert view.calls == ["dress", f"load {sign_in_window.CLEAN_URL}"]


def test_a_visit_that_cannot_sign_in_still_opens_the_page_and_logs_it(quick, caplog):
    asked = threading.Event()
    asked.set()
    view = FakeWebView([], sign_in="not signed in")
    sign_in_window._visit(view, threading.Event(), asked, {"token": "secret-tok"}, "dress", "secret-tok", "https://x")
    assert "load https://x" in view.calls and "could not sign the TCG+ window in" in caplog.text
    assert "secret-tok" not in caplog.text


def test_a_token_with_quotes_cannot_break_out_of_the_sign_in_script():
    token = 'a"); evil(); ("'
    script = sign_in_window.SIGNED_IN_AS.format(key=json.dumps("userToken"), token=json.dumps(token))
    assert f"localStorage.setItem({json.dumps('userToken')}, {json.dumps(token)});" in script
    assert 'a"); evil()' not in script


def test_a_session_that_will_not_clear_is_logged(quick, caplog):
    view, sent = FakeWebView(["tok"], forget=["forgotten"] + ["kept"] * 5), []  # clears at the start, not after
    sign_in_window._watch(view, threading.Event(), threading.Event(), sent.append, "dress")
    assert view.calls.count("forget") == 6 and "could not clear the TCG+ session" in caplog.text
    assert sent == [{"token": "tok"}]  # the player is still signed in; the leftover is in the log


def test_a_leftover_session_stops_the_sign_in_before_the_site_opens(quick, caplog):
    view, sent = FakeWebView(["someone-elses"], forget="kept"), []
    sign_in_window._watch(view, threading.Event(), threading.Event(), sent.append, "dress")
    assert sent == [{"error": "could not clear an earlier TCG+ session from the window's profile"}]
    assert "read" not in view.calls and view.calls[-1] == "destroy"


def test_a_leftover_session_stops_a_visit_before_the_page_opens(quick):
    view, held = FakeWebView([], forget="kept"), {"token": "tok"}
    sign_in_window._visit(view, threading.Event(), threading.Event(), held, "dress", "tok", "https://x")
    assert held["error"].startswith("could not clear an earlier TCG+ session")
    assert "load https://x" not in view.calls and view.calls[-1] == "destroy"


def test_the_window_needs_the_app_to_start_it(monkeypatch):
    monkeypatch.delenv(SIGN_IN_ENV, raising=False)
    assert sign_in_window.run_window() == 2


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
        self.window.events = type(
            "WindowEvents", (), {"loaded": _Events(), "closed": _Events(), "closing": _Events()}
        )()
        self.window.destroyed = False
        self.window.destroy = lambda: setattr(self.window, "destroyed", True)
        return self.window

    def start(self, func, args, **options):
        if self.error is not None:
            raise self.error
        self.started = (func, args, options)


ESCAPED_LOOK = {
    "title": "Sign <in>",
    "visit_title": "Cancel <there>",
    "loading": "Loading <b>",
    "close": "Close",
    "bg": "#111",
    "fg": "#eee",
    "dim": "#999",
    "line": "#333",
}


def _run_window(monkeypatch, engine: _FakeEngine, over=(100, 50, 1200, 900), visit=None):
    import sys

    sent: list = []
    monkeypatch.setitem(sys.modules, "webview", engine)
    monkeypatch.setattr(sign_in_window, "sender", lambda port, secret: sent.append)
    config = {
        "port": 5000,
        "secret": "s",
        "storage": "C:/profile",
        "look": ESCAPED_LOOK,
        "over": list(over) if over else None,
    }
    if visit is not None:
        config["visit"] = visit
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
    created["js_api"].close()  # the title bar's close button: the worker clears the session, then closes
    assert args[2].is_set() and not engine.window.destroyed
    assert SIGN_IN_ENV not in __import__("os").environ  # the secret doesn't linger in the environment


def test_the_window_process_without_the_app_position(monkeypatch):
    engine = _FakeEngine()
    code, _ = _run_window(monkeypatch, engine, over=None)
    assert code == 0 and engine.created["x"] >= 0


def test_an_engine_failure_is_sent_back_to_the_app(monkeypatch, caplog):
    code, sent = _run_window(monkeypatch, _FakeEngine(error=RuntimeError("no WebView2")))
    assert code == 1 and sent == [{"error": "RuntimeError: no WebView2"}]
    assert "TCG+ window failed" in caplog.text


def test_the_window_process_for_a_visit_sends_back_the_token_once_closed(monkeypatch):
    engine = _FakeEngine()
    code, sent = _run_window(monkeypatch, engine, visit={"token": "tok", "url": "https://x/event/5"})
    assert code == 0 and sent == [{"token": "tok"}]  # the fake engine runs no page, so nothing renewed it
    assert engine.created["title"] == "Cancel <there>"
    func, args, _ = engine.started
    assert func is sign_in_window._visit and args[0] is engine.window and args[-2:] == ("tok", "https://x/event/5")
    asked = args[2]
    engine.created["js_api"].close()  # the title bar's close button: the window clears the session first
    assert asked.is_set() and not engine.window.destroyed


def test_a_visit_without_its_page_is_refused(monkeypatch):
    code, sent = _run_window(monkeypatch, _FakeEngine(), visit={"token": "tok"})
    assert code == 2 and sent == []


def test_the_title_bars_close_button_does_nothing_before_the_window_is_attached():
    sign_in_window._Api().close()


def test_the_window_ends_its_watch_when_closed_while_reading(quick):
    closed, sent = threading.Event(), []
    view = FakeWebView([None, None], on_read=closed.set)
    sign_in_window._watch(view, closed, threading.Event(), sent.append, "dress")
    assert view.calls.count("read") == 1 and sent == [] and "destroy" not in view.calls


@pytest.mark.parametrize("recorded", [json.dumps(["odd", 5, None]), json.dumps({"method": "GET"}), "[]"])
def test_a_record_of_calls_that_are_not_calls_logs_nothing(recorded, caplog):
    with caplog.at_level(logging.DEBUG, logger="bounty_board.adapters.tcg_plus.sign_in_window"):
        sign_in_window._log_calls(recorded)
    assert "TCG+ site called" not in caplog.text and "unreadable" not in caplog.text


@pytest.mark.regression
def test_a_sign_in_window_asked_to_close_leaves_no_session_behind(quick):
    """Only a token read ended with the session cleared: closing the window while signed in to the site (but
    before the next read) left that player's session in the window's profile."""
    asked = threading.Event()
    view, sent = FakeWebView([None], on_read=asked.set), []
    sign_in_window._watch(view, threading.Event(), asked, sent.append, "dress")
    assert view.calls[-4:] == ["read", "cookies", "forget", "destroy"] and sent == []


@pytest.mark.regression
def test_alt_f4_is_held_until_the_session_is_cleared_then_let_through():
    """Alt+F4 closed the window at once, skipping the clean-up the title bar's button runs."""
    asked = threading.Event()
    closing = sign_in_window._ask_first(asked)
    assert closing() is False and asked.is_set(), "the first try only asks: the worker clears the session"
    assert closing() is True, "the worker's own close, or a second try, goes through"


def test_the_workers_own_close_is_never_held_back():
    asked, view = threading.Event(), FakeWebView([])
    closing = sign_in_window._ask_first(asked)
    sign_in_window._leave(view, asked)
    assert view.calls == ["destroy"] and closing() is True


def test_the_window_process_holds_every_close_until_the_session_is_cleared(monkeypatch):
    engine = _FakeEngine()
    _run_window(monkeypatch, engine)
    [closing] = engine.window.events.closing.handlers
    assert closing() is False and closing() is True
    asked = engine.started[1][2]
    assert asked.is_set()
