#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 14:02:37.316273
Revised: 2026/10/27 14:02:37.316273

A window's second process (``window_process``): starting it with its settings,
reading them back there, the one message it answers with (secret checked,
garbage ignored), and ending it. Real sockets on 127.0.0.1, fake processes.
"""

import json
import socket
import subprocess
import threading

import pytest

from bounty_board.adapters.windows import window_process
from bounty_board.adapters.windows.window_process import Outcome, end, listen, receive, sender, settings, start
from tests.adapters.windows.process_fakes import FakeProcess, FakeStarter

ENV = "BOUNTY_BOARD_TEST_WINDOW"


def test_start_hands_the_settings_over_and_logs_to_the_window_file(tmp_path):
    starter = FakeStarter(ENV)
    log = tmp_path / "logs" / "w.log"
    process = start(["app.exe", "--flag"], ENV, {"port": 1, "secret": "s"}, log, starter)
    assert process is starter.process and starter.args == ["app.exe", "--flag"]
    assert starter.config == {"port": 1, "secret": "s"} and log.exists()


def test_the_settings_are_read_once_and_leave_the_environment(monkeypatch):
    monkeypatch.setenv(ENV, json.dumps({"secret": "s"}))
    assert settings(ENV) == {"secret": "s"}
    with pytest.raises(KeyError):
        settings(ENV)


def test_settings_that_are_not_an_object_are_refused(monkeypatch):
    monkeypatch.setenv(ENV, "[1, 2]")
    with pytest.raises(ValueError, match="not an object"):
        settings(ENV)


def test_the_window_reports_back_to_the_app():
    with socket.create_server(("127.0.0.1", 0)) as server:
        server.settimeout(5)
        send = sender(server.getsockname()[1], "s3cret")
        threading.Thread(target=send, args=({"token": "tok"},), daemon=True).start()
        conn, _ = server.accept()
        assert receive(conn, "test window") == {"secret": "s3cret", "token": "tok"}


def test_a_big_message_comes_through_whole():
    page = "<p>" + "x" * 2_000_000 + "</p>"
    with socket.create_server(("127.0.0.1", 0)) as server:
        server.settimeout(5)
        threading.Thread(target=sender(server.getsockname()[1], "s"), args=({"html": page},), daemon=True).start()
        conn, _ = server.accept()
        assert receive(conn, "test window", limit=16_000_000)["html"] == page


def test_an_app_that_is_gone_is_logged(caplog):
    with socket.create_server(("127.0.0.1", 0)) as server:
        port = server.getsockname()[1]
    sender(port, "x")({"token": "tok"})
    assert "could not reach the app" in caplog.text and "tok" not in caplog.text


def _listen(script, stop=lambda: False):
    """Run ``listen`` against a fake window playing ``script(starter)``."""
    with socket.create_server(("127.0.0.1", 0)) as server:
        server.settimeout(0.02)
        starter = FakeStarter(ENV, script)
        starter(["app"], {ENV: json.dumps({"port": server.getsockname()[1], "secret": "right"})})
        return listen(server, starter.process, "right", stop, "test window"), starter


def test_listen_returns_the_message_with_the_secret(caplog):
    def script(starter):
        starter.send({"token": "planted"}, secret="guess")
        with socket.create_connection(("127.0.0.1", starter.config["port"]), timeout=5) as conn:
            conn.sendall(b"not json")
        starter.send({"token": "real"})

    outcome, _ = _listen(script)
    assert outcome == Outcome(message={"secret": "right", "token": "real"})
    assert "ignored a connection to the test window port without the window's secret" in caplog.text
    assert "unreadable message on the test window port" in caplog.text and "planted" not in caplog.text


def test_listen_returns_the_exit_code_of_a_window_that_ends_first():
    outcome, _ = _listen(lambda s: s.process.end(3))
    assert outcome == Outcome(exit_code=3)


def test_listen_stops_when_told():
    stop = threading.Event()
    outcome, _ = _listen(lambda s: stop.set(), stop.is_set)
    assert outcome is None


def test_a_window_ended_while_stopping_is_no_exit_code():
    stop = threading.Event()

    def script(starter):
        stop.set()
        starter.process.end(1)

    outcome, _ = _listen(script, stop.is_set)
    assert outcome is None


def test_a_window_that_closes_in_time_is_not_killed():
    process = FakeProcess()
    process.end(0)
    end(process, 0.01, "test window")
    assert not process.killed


def test_a_window_that_will_not_close_is_killed():
    process = FakeProcess()
    end(process, 0.01, "test window")
    assert process.killed


def test_a_window_that_will_not_end_is_logged(caplog):
    class Stuck:
        def wait(self, timeout):
            raise subprocess.TimeoutExpired("window", timeout)

        def kill(self):
            raise OSError("access denied")

    end(Stuck(), 0.01, "TCG+ sign-in window")
    assert "could not end the TCG+ sign-in window: access denied" in caplog.text


def test_a_script_that_cannot_run_yet_gives_none():
    class Navigating:
        def evaluate_js(self, script):
            raise RuntimeError("navigating")

    assert window_process.evaluate(Navigating(), "1") is None
