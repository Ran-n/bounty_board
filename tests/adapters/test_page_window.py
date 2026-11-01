#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 14:02:37.397952
Revised: 2026/11/01 17:05:20.046267

The hidden page window: the app's side of it (starting the window's process,
what comes back on the socket, the time limit, closing) with a fake process;
and the window's own loop (wait for the page past any challenge, send its
HTML, close) against a fake pywebview window. A real window needs WebView2,
so none is opened here.
"""

import json
import sys
import threading
from pathlib import Path

import pytest

from bounty_board.adapters import page_window
from bounty_board.adapters.page_window import READ_PAGE_ENV, PageWindow, PageWindowError
from tests.adapters.windows.process_fakes import FakeStarter

URL = "https://www.tixr.com/e/200848"


def _window(tmp_path: Path, starter: FakeStarter, wait_seconds: float = 5.0) -> PageWindow:
    return PageWindow(
        lambda: ["app.exe", "--read-page"],
        tmp_path / "profile",
        tmp_path / "logs" / "page-window.log",
        popen=starter,
        poll_seconds=0.02,
        wait_seconds=wait_seconds,
        quit_seconds=0.5,
    )


def _answers(message: dict):
    def script(starter):
        starter.send(message)
        starter.process.end(0)

    return FakeStarter(READ_PAGE_ENV, script)


# ---------------------------------------------------------------- the app's side


def test_the_page_comes_back(tmp_path, caplog):
    caplog.set_level("INFO")
    starter = _answers({"html": "<p>Price $40</p>"})
    assert _window(tmp_path, starter).read(URL) == "<p>Price $40</p>"
    assert starter.args == ["app.exe", "--read-page"]
    assert starter.config["url"] == URL and starter.config["storage"] == str(tmp_path / "profile")
    assert len(starter.config["secret"]) >= 32 and not starter.process.killed
    assert f"read {URL} in the page window (16 characters)" in caplog.text


def test_the_windows_error_comes_back(tmp_path):
    starter = _answers({"error": "not loaded after 30 s"})
    with pytest.raises(PageWindowError, match="not loaded after 30 s"):
        _window(tmp_path, starter).read(URL)


def test_a_window_that_ends_without_answering_says_so(tmp_path):
    starter = FakeStarter(READ_PAGE_ENV, lambda s: s.process.end(3))
    with pytest.raises(PageWindowError, match="exit code 3, see page-window.log"):
        _window(tmp_path, starter).read(URL)


def test_a_window_that_never_answers_is_ended(tmp_path):
    starter = FakeStarter(READ_PAGE_ENV)
    with pytest.raises(PageWindowError, match="no answer in 0.1 s"):
        _window(tmp_path, starter, wait_seconds=0.1).read(URL)
    assert starter.process.killed


def test_a_window_that_will_not_start(tmp_path):
    def broken(*args, **kwargs):
        raise OSError("not found")

    window = PageWindow(lambda: ["x"], tmp_path, tmp_path / "w.log", popen=broken)
    with pytest.raises(PageWindowError, match="could not start the page window: not found"):
        window.read(URL)
    with pytest.raises(PageWindowError, match="not found"):  # and the next read tries afresh
        window.read(URL)


def test_close_ends_the_open_window_and_refuses_more(tmp_path):
    starter = FakeStarter(READ_PAGE_ENV)
    window = _window(tmp_path, starter)
    result = {}

    def read():
        try:
            window.read(URL)
        except PageWindowError as ex:
            result["error"] = str(ex)

    worker = threading.Thread(target=read)
    worker.start()
    starter.wait_started()
    window.close()
    worker.join(5)
    assert result == {"error": "the app is closing"} and starter.process.killed
    with pytest.raises(PageWindowError, match="closing"):
        window.read(URL)
    assert starter.starts == 1


def test_close_with_no_window_is_harmless(tmp_path):
    _window(tmp_path, FakeStarter(READ_PAGE_ENV)).close()


def test_one_window_at_a_time(tmp_path):
    first = threading.Event()
    starts: list[int] = []

    def script(starter):
        starts.append(len(starts))
        if len(starts) == 1:
            first.wait(5)
        starter.send({"html": f"page {len(starts)}"})
        starter.process.end(0)

    starter = FakeStarter(READ_PAGE_ENV, script)
    window = _window(tmp_path, starter)
    results: list[str] = []
    one = threading.Thread(target=lambda: results.append(window.read(URL)))
    one.start()
    starter.wait_started()
    two = threading.Thread(target=lambda: results.append(window.read(URL)))
    two.start()
    two.join(0.2)
    assert two.is_alive() and starter.starts == 1  # the second waits for the first window
    first.set()
    one.join(5)
    two.join(5)
    assert results == ["page 1", "page 2"] and starter.starts == 2


# ---------------------------------------------------------------- the window's own process


class FakePage:
    """A hidden pywebview window: ``states`` is what each load check finds (``True`` = loaded)."""

    def __init__(self, states, html="<html>ok</html>", challenged=False) -> None:
        self.states = list(states)
        self.html = html
        self.challenged = challenged
        self.destroyed = False

    def evaluate_js(self, script: str):
        if script == page_window.LOADED:
            value = self.states.pop(0) if self.states else False
            if isinstance(value, Exception):
                raise value
            return value
        if script == page_window.HTML:
            return self.html
        if script == page_window.CHALLENGED:
            return self.challenged
        raise AssertionError(f"unexpected script {script}")

    def destroy(self) -> None:
        self.destroyed = True


@pytest.fixture
def quick(monkeypatch):
    monkeypatch.setattr(page_window, "TICK_SECONDS", 0.001)
    monkeypatch.setattr(page_window, "SETTLE_SECONDS", 0.001)
    monkeypatch.setattr(page_window, "LOAD_SECONDS", 0.2)


def test_the_window_sends_the_page_once_loaded(quick):
    view, sent = FakePage([False, RuntimeError("navigating"), True]), []
    page_window._read(view, sent.append)
    assert sent == [{"html": "<html>ok</html>"}] and view.destroyed and view.states == []


def test_a_page_still_behind_a_challenge_is_an_error(quick):
    view, sent = FakePage([], challenged=True), []
    page_window._read(view, sent.append)
    assert sent == [{"error": "still behind the bot wall's challenge after 0.2 s"}] and view.destroyed


def test_a_page_that_never_loads_is_an_error(quick):
    view, sent = FakePage([]), []
    page_window._read(view, sent.append)
    assert sent == [{"error": "not loaded after 0.2 s"}] and view.destroyed


def test_the_load_check_waits_for_the_challenge_to_go():
    assert "captcha-delivery" in page_window.LOADED and "!!document.querySelector" in page_window.LOADED
    assert 'document.readyState === "complete"' in page_window.LOADED
    assert "captcha-delivery" in page_window.CHALLENGED


def test_the_window_needs_the_app_to_start_it(monkeypatch):
    monkeypatch.delenv(READ_PAGE_ENV, raising=False)
    assert page_window.run_reader() == 2


class _FakeEngine:
    """Stands in for the ``webview`` module: windows recorded, ``start`` recorded or failing."""

    def __init__(self, error: Exception | None = None) -> None:
        self.error = error
        self.created: tuple = ()
        self.started: tuple = ()

    def create_window(self, title, url, **options):
        self.created = (title, url, options)
        return "window"

    def start(self, func, args, **options):
        if self.error is not None:
            raise self.error
        self.started = (func, args, options)


def _run_reader(monkeypatch, engine: _FakeEngine):
    sent: list = []
    monkeypatch.setitem(sys.modules, "webview", engine)
    monkeypatch.setattr(page_window, "sender", lambda port, secret: sent.append)
    monkeypatch.setenv(READ_PAGE_ENV, json.dumps({"port": 5000, "secret": "s", "storage": "C:/p", "url": URL}))
    return page_window.run_reader(), sent


def test_the_window_process_opens_a_hidden_window_on_the_page(monkeypatch):
    engine = _FakeEngine()
    code, sent = _run_reader(monkeypatch, engine)
    assert code == 0 and sent == []
    assert engine.created == ("Bounty Board", URL, {"hidden": True})
    func, args, options = engine.started
    assert func is page_window._read and args == ("window", sent.append)
    assert options == {"private_mode": False, "storage_path": "C:/p"}
    assert READ_PAGE_ENV not in __import__("os").environ


def test_an_engine_failure_is_sent_back_to_the_app(monkeypatch, caplog):
    code, sent = _run_reader(monkeypatch, _FakeEngine(error=RuntimeError("no WebView2")))
    assert code == 1 and sent == [{"error": "RuntimeError: no WebView2"}]
    assert "page window failed" in caplog.text


def test_a_page_that_loads_but_cannot_be_read_keeps_waiting_then_errors(quick):
    view, sent = FakePage([True], html=None), []
    page_window._read(view, sent.append)
    assert sent == [{"error": "not loaded after 0.2 s"}] and view.destroyed
