#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 14:02:37.316273
Revised: 2026/11/15 00:18:12.701125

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


@pytest.mark.regression
def test_the_packaged_pythons_inspect_flag_is_not_passed_on(tmp_path, monkeypatch):
    """The packaged executable sets PYTHONINSPECT for its Python; a window started with it would never end."""
    monkeypatch.setenv("PYTHONINSPECT", "1")
    monkeypatch.setenv("PYTHONHOME", r"C:\Apps\Bounty Board")
    starter = FakeStarter(ENV)
    start(["pythonw.exe"], ENV, {}, tmp_path / "w.log", starter)
    assert "PYTHONINSPECT" not in starter.env and starter.env["PYTHONHOME"] == r"C:\Apps\Bounty Board"


@pytest.mark.regression
def test_a_full_window_log_is_moved_aside_before_the_next_window(tmp_path, monkeypatch):
    """The window logs were opened for appending and never trimmed, so they grew without end."""
    monkeypatch.setattr(window_process, "MAX_LOG_BYTES", 10)
    log = tmp_path / "w.log"
    log.write_bytes(b"old run, long enough")
    (tmp_path / "w.log.1").write_bytes(b"older")
    start(["app.exe"], ENV, {}, log, FakeStarter(ENV))
    assert (tmp_path / "w.log.1").read_bytes() == b"old run, long enough" and log.read_bytes() == b""


def test_a_window_log_under_the_limit_is_kept(tmp_path, monkeypatch):
    monkeypatch.setattr(window_process, "MAX_LOG_BYTES", 100)
    log = tmp_path / "w.log"
    log.write_bytes(b"short")
    start(["app.exe"], ENV, {}, log, FakeStarter(ENV))
    assert log.read_bytes() == b"short" and not (tmp_path / "w.log.1").exists()


def test_a_full_window_log_that_cannot_move_is_appended_to_with_a_warning(tmp_path, monkeypatch, caplog):
    monkeypatch.setattr(window_process, "MAX_LOG_BYTES", 1)
    log = tmp_path / "w.log"
    log.write_bytes(b"held open")

    def refuse(self, target):
        raise PermissionError("in use")

    monkeypatch.setattr(type(log), "replace", refuse)
    with caplog.at_level("WARNING", logger=window_process.logger.name):
        start(["app.exe"], ENV, {}, log, FakeStarter(ENV))
    assert log.read_bytes() == b"held open" and "could not move the full window log w.log aside" in caplog.text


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


@pytest.mark.regression
def test_non_latin_text_goes_out_as_utf8_not_escapes():
    """Messages went out escaped as ASCII, so a Japanese page took six bytes a character and could pass the size cap."""
    with socket.create_server(("127.0.0.1", 0)) as server:
        server.settimeout(5)
        threading.Thread(target=sender(server.getsockname()[1], "s"), args=({"html": "東京"},), daemon=True).start()
        conn, _ = server.accept()
        with conn:
            conn.settimeout(5)
            raw = b""
            while chunk := conn.recv(65536):
                raw += chunk
    assert "東京".encode() in raw and json.loads(raw)["html"] == "東京"


def test_a_message_over_the_limit_is_ignored_and_named(caplog):
    with socket.create_server(("127.0.0.1", 0)) as server:
        server.settimeout(5)
        threading.Thread(target=sender(server.getsockname()[1], "s"), args=({"html": "x" * 1000},), daemon=True).start()
        conn, _ = server.accept()
        assert receive(conn, "test window", limit=100) is None
    assert "ignored a message over 100 bytes on the test window port" in caplog.text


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


@pytest.mark.regression
def test_a_secret_outside_ascii_is_ignored_not_a_crash(caplog):
    """``hmac.compare_digest`` raises TypeError on non-ASCII text: any local process could end the listener."""

    def script(starter):
        starter.send({"token": "planted"}, secret="clé")
        starter.send({"token": "real"})

    outcome, _ = _listen(script)
    assert outcome == Outcome(message={"secret": "right", "token": "real"})
    assert "without the window's secret" in caplog.text and "planted" not in caplog.text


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


@pytest.mark.regression
def test_an_answer_sent_just_before_the_window_ended_is_not_lost():
    """``listen`` saw the exit code first and returned it, leaving the answer queued on the socket unread."""
    with socket.create_server(("127.0.0.1", 0)) as server:
        server.settimeout(0.02)
        process = FakeProcess()
        sender(server.getsockname()[1], "right")({"token": "renewed"})
        process.end(0)
        outcome = listen(server, process, "right", lambda: False, "test window")
        assert outcome == Outcome(message={"secret": "right", "token": "renewed"})
        assert server.gettimeout() == pytest.approx(0.02)


def test_a_window_that_ended_with_only_a_stranger_queued_gives_its_exit_code(caplog):
    with socket.create_server(("127.0.0.1", 0)) as server:
        server.settimeout(0.02)
        process = FakeProcess()
        sender(server.getsockname()[1], "guess")({"token": "planted"})
        process.end(4)
        assert listen(server, process, "right", lambda: False, "test window") == Outcome(exit_code=4)
    assert "without the window's secret" in caplog.text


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


def test_a_window_that_ended_while_the_caller_gave_up_gives_nothing():
    """``stop`` turning true after the exit was seen (the caller no longer wants the outcome) wins over the code."""
    with socket.create_server(("127.0.0.1", 0)) as server:
        server.settimeout(0.02)
        process = FakeProcess()
        process.end(5)
        answers = iter([False, True])
        assert listen(server, process, "right", lambda: next(answers), "test window") is None
