#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:13.790929
Revised: 2026/11/30 12:15:11.166620

The entry points: the start-up order and clean-up of ``run``, the sign-in and page window flags, the
uptime line on exit, and ``src/main.py`` for ``flet build``.
"""

import os
from pathlib import Path

import pytest

from bounty_board.__main__ import uptime


@pytest.mark.parametrize(
    ("seconds", "text"),
    [(0.4, "0 s"), (38.9, "38 s"), (60, "1 min"), (14 * 60 + 5, "14 min"), (2 * 3600 + 14 * 60 + 59, "2 h 14 min")],
)
def test_uptime(seconds, text):
    assert uptime(seconds) == text


class _Recorder:
    """Stands in for everything ``run`` starts, recording each step in ``calls``."""

    def __init__(self, monkeypatch, *, first=True, window=None) -> None:
        import types

        from bounty_board import __main__ as main

        self.calls: list[tuple] = []
        calls = self.calls
        self.window = window
        recorder = self

        class Instance:
            def __init__(self, path):
                calls.append(("lock", path.name))

            def acquire(self):
                return first

            def ask_existing_to_show(self):
                calls.append(("show existing",))

            def listen(self, show):
                calls.append(("listen",))

            def release(self):
                calls.append(("release",))

        self.running: list[str] = []
        running = self.running

        class Mark:
            def hold(self):
                running.append("hold")
                return True

            def release(self):
                running.append("release")

        class Tray:
            def __init__(self, on_open, on_check, on_quit):
                calls.append(("tray",))

            def relabel(self):
                calls.append(("relabel",))

            def start(self):
                calls.append(("tray start",))

            def stop(self):
                calls.append(("tray stop",))

        class App:
            def __init__(self, services, start_hidden, icon, on_loop, updated_from=None, before_close=None):
                calls.append(("app", start_hidden, icon.name))
                recorder.updated_from = updated_from
                recorder.before_close = before_close

            def main(self, page):
                pass

            show = quit = main

        services = types.SimpleNamespace(
            start_at_logon=types.SimpleNamespace(sync=lambda: calls.append(("sync logon",))),
            scheduler=types.SimpleNamespace(
                trigger_check=lambda: None, start=lambda: calls.append(("scheduler start",))
            ),
            settings=types.SimpleNamespace(subscribe=lambda listener: calls.append(("subscribe",))),
            auto_entries=types.SimpleNamespace(start=lambda: calls.append(("auto entries start",))),
            licence_checks=types.SimpleNamespace(start=lambda: calls.append(("licence checks start",))),
        )
        built = types.SimpleNamespace(services=services, close=lambda: calls.append(("close",)))
        self.services = services

        def fake_run(target, view):
            calls.append(("window", view))
            if recorder.close_window_first:  # the built app: the window releases everything as it closes
                calls.append(("released by the window",))
                recorder.before_close()
            if recorder.window is not None:
                raise recorder.window

        monkeypatch.setattr(main.paths, "data_dir", lambda: self.tmp)
        monkeypatch.setattr(main, "setup_logging", lambda folder: calls.append(("logging",)))
        monkeypatch.setattr(main.crash_hooks, "install", lambda: calls.append(("crash hooks",)))
        monkeypatch.setattr(main, "log_run_header", lambda *a: calls.append(("header",)))
        monkeypatch.setattr(main, "SingleInstance", Instance)
        monkeypatch.setattr(main, "RunningMark", Mark)
        monkeypatch.setattr(main.container, "build", lambda *a: calls.append(("build",)) or built)
        monkeypatch.setattr(main, "write_ico", lambda path: path)
        monkeypatch.setattr(main, "DesktopApp", App)
        monkeypatch.setattr(main, "TrayIcon", Tray)
        monkeypatch.setattr(main.socket_close, "install", lambda: calls.append(("socket close",)))
        monkeypatch.setattr(main.ft, "run", fake_run)
        monkeypatch.setattr(main, "quit_on_signals", self._signals)
        monkeypatch.setattr(main, "run_window", lambda: calls.append(("sign-in window",)) or 0)
        monkeypatch.setattr(main, "run_reader", lambda: calls.append(("page window",)) or 0)

        def finish(*args):
            calls.append(("finish update", *args))
            return recorder.finish_code

        self.finish_code = 0
        self.close_window_first = False
        self.updated_from = "not passed"
        monkeypatch.setattr(main.update_install, "finish", finish)
        self.main = main

    def _signals(self, quit_app):
        self.calls.append(("signals",))
        self.quit_app = quit_app

    def run(self, monkeypatch, tmp_path, *argv):
        self.tmp = tmp_path
        monkeypatch.setattr(self.main.sys, "argv", ["bounty-board", *argv])
        self.main.run()
        return [c[0] for c in self.calls]


STARTED = [
    "logging",
    "crash hooks",
    "header",
    "lock",
    "signals",
    "build",
    "sync logon",
    "app",
    "tray",
    "subscribe",
    "listen",
    "tray start",
    "scheduler start",
    "auto entries start",
    "licence checks start",
    "socket close",
    "window",
]
STOPPED = ["tray stop", "close", "release"]


def test_run_logs_first_then_starts_everything_and_cleans_up(monkeypatch, tmp_path):
    import flet as ft

    rec = _Recorder(monkeypatch)
    assert rec.run(monkeypatch, tmp_path) == STARTED + STOPPED
    assert ("app", False, "icon.ico") in rec.calls
    assert ("window", ft.AppView.FLET_APP_HIDDEN) in rec.calls


def test_minimized_starts_hidden(monkeypatch, tmp_path):
    rec = _Recorder(monkeypatch)
    rec.run(monkeypatch, tmp_path, "--minimized")
    assert ("app", True, "icon.ico") in rec.calls


@pytest.mark.regression
def test_the_packaged_logon_launcher_starts_hidden(monkeypatch, tmp_path):
    """The built executable takes no ``--minimized``; the start-at-logon launcher sets it in the environment."""
    monkeypatch.setenv("BOUNTY_BOARD_MINIMIZED", "1")
    rec = _Recorder(monkeypatch)
    rec.run(monkeypatch, tmp_path)
    assert ("app", True, "icon.ico") in rec.calls
    assert "BOUNTY_BOARD_MINIMIZED" not in os.environ, "a second window would start minimized too"


@pytest.mark.regression
def test_a_data_folder_that_cannot_be_used_is_said_and_nothing_starts(monkeypatch, tmp_path, caplog):
    """Creating the log folder raised before any logging existed: the app ended without a word."""
    rec = _Recorder(monkeypatch)

    def refused(folder):
        raise PermissionError(13, "Access is denied", str(folder))

    monkeypatch.setattr(rec.main, "setup_logging", refused)
    monkeypatch.setattr(rec.main.paths, "log_dir", lambda: tmp_path / "logs")
    monkeypatch.setattr(rec.main.logging, "basicConfig", lambda **_: None)  # the suite's own handlers stay
    with caplog.at_level("CRITICAL", logger="bounty_board.main"), pytest.raises(SystemExit) as stopped:
        rec.run(monkeypatch, tmp_path)
    assert stopped.value.code == 1 and rec.calls == []
    assert "can't start: its data folder can't be used" in caplog.text and "Access is denied" in caplog.text


def test_a_second_start_shows_the_first_window_and_stops(monkeypatch, tmp_path):
    rec = _Recorder(monkeypatch, first=False)
    assert rec.run(monkeypatch, tmp_path) == ["logging", "crash hooks", "header", "lock", "show existing"]


def test_ctrl_c_still_cleans_up(monkeypatch, tmp_path, caplog):
    rec = _Recorder(monkeypatch, window=KeyboardInterrupt())
    with caplog.at_level("INFO", "bounty_board.main"):
        assert rec.run(monkeypatch, tmp_path)[-3:] == STOPPED
    assert "interrupted" in caplog.text and "stopped after" in caplog.text


def test_a_fatal_error_is_logged_cleaned_up_and_raised(monkeypatch, tmp_path, caplog):
    rec = _Recorder(monkeypatch, window=RuntimeError("no display"))
    with caplog.at_level("ERROR", "bounty_board.main"), pytest.raises(RuntimeError, match="no display"):
        rec.run(monkeypatch, tmp_path)
    assert [c[0] for c in rec.calls][-3:] == STOPPED
    assert any(r.message == "fatal error" and r.exc_info for r in caplog.records)


def test_a_failed_start_releases_the_lock_without_a_tray(monkeypatch, tmp_path):
    from bounty_board import __main__ as main

    rec = _Recorder(monkeypatch)

    def broken(*a):
        raise OSError("database is locked")

    monkeypatch.setattr(main.container, "build", broken)
    with pytest.raises(OSError):
        rec.run(monkeypatch, tmp_path)
    assert [c[0] for c in rec.calls][-1] == "release" and ("tray stop",) not in rec.calls


@pytest.mark.regression
def test_a_stop_signal_while_the_services_are_built_finds_no_window_and_stops_like_ctrl_c(monkeypatch, tmp_path):
    """The handlers were set only after the build: a stop during a database upgrade ended the process on the
    spot, the lock and the installer's mark still held."""
    from bounty_board import __main__ as main

    rec = _Recorder(monkeypatch)

    def stopped_meanwhile(*a):
        assert rec.quit_app() is False, "no window yet: the handler raises KeyboardInterrupt on this answer"
        raise KeyboardInterrupt

    monkeypatch.setattr(main.container, "build", stopped_meanwhile)
    rec.run(monkeypatch, tmp_path)
    assert [c[0] for c in rec.calls][-2:] == ["signals", "release"] and rec.running == ["hold", "release"]


@pytest.mark.regression
def test_a_logon_entry_the_registry_refuses_is_logged_and_the_app_still_starts(monkeypatch, tmp_path, caplog):
    """A policy on the Run key made the sync raise OSError: a fatal error, no window and no tray."""
    rec = _Recorder(monkeypatch)

    def refused():
        raise PermissionError(5, "Access is denied")

    rec.services.start_at_logon.sync = refused
    with caplog.at_level("ERROR", logger="bounty_board.main"):
        started = rec.run(monkeypatch, tmp_path)
    assert "window" in started and started[-3:] == STOPPED
    assert "start-at-logon entry could not be brought in line" in caplog.text and "Access is denied" in caplog.text


@pytest.mark.regression
def test_a_step_that_fails_while_stopping_does_not_skip_the_rest(monkeypatch, tmp_path, caplog):
    """A tray that raised on stop left the services open and both locks held."""
    rec = _Recorder(monkeypatch)

    def stuck(self):
        raise RuntimeError("tray thread is gone")

    monkeypatch.setattr(rec.main.TrayIcon, "stop", stuck)
    with caplog.at_level("ERROR", logger="bounty_board.main"):
        started = rec.run(monkeypatch, tmp_path)
    assert started[-2:] == ["close", "release"] and rec.running == ["hold", "release"]
    assert "stopping the tray failed" in caplog.text


def test_the_sign_in_flag_only_runs_the_sign_in_window(monkeypatch, tmp_path):
    from bounty_board.adapters.tcg_plus.sign_in_window import SIGN_IN_FLAG

    rec = _Recorder(monkeypatch)
    with pytest.raises(SystemExit) as stopped:
        rec.run(monkeypatch, tmp_path, SIGN_IN_FLAG)
    assert stopped.value.code == 0 and [c[0] for c in rec.calls] == ["sign-in window"]


def test_the_read_page_flag_only_runs_the_page_window(monkeypatch, tmp_path):
    from bounty_board.adapters.page_window import READ_PAGE_FLAG

    rec = _Recorder(monkeypatch)
    with pytest.raises(SystemExit) as stopped:
        rec.run(monkeypatch, tmp_path, READ_PAGE_FLAG)
    assert stopped.value.code == 0 and [c[0] for c in rec.calls] == ["page window"]


def test_the_flet_build_entry_point_runs_the_app(monkeypatch):
    """``flet build`` runs ``src/main.py``; it must start the same app as ``bounty-board``."""
    import runpy
    from pathlib import Path

    from bounty_board import __main__ as main

    started = []
    monkeypatch.setattr(main, "run", lambda: started.append(True))
    runpy.run_path(str(Path(__file__).parents[1] / "src" / "main.py"), run_name="__main__")
    assert started == [True]


@pytest.mark.regression
def test_stop_signals_quit_the_app_like_the_tray_does(monkeypatch, caplog):
    """Only Ctrl+C was handled: Ctrl+Break, closing the console or SIGTERM ended the app without its cleanup."""
    import signal

    from bounty_board import __main__ as main

    handlers = {}
    monkeypatch.setattr(main.signal, "signal", lambda number, handler: handlers.__setitem__(number, handler))
    quits = []
    main.quit_on_signals(lambda: quits.append(True) or True)
    expected = {getattr(signal, n) for n in main.STOP_SIGNALS if hasattr(signal, n)}
    assert set(handlers) == expected and signal.SIGTERM in expected
    with caplog.at_level("INFO", logger="bounty_board.main"):
        handlers[signal.SIGTERM](signal.SIGTERM, None)
    assert quits == [True] and "SIGTERM received: quitting" in caplog.text


def test_a_platform_without_sigbreak_still_handles_sigterm(monkeypatch):
    import signal

    from bounty_board import __main__ as main

    handlers = {}
    monkeypatch.delattr(main.signal, "SIGBREAK", raising=False)
    monkeypatch.setattr(main.signal, "signal", lambda number, handler: handlers.__setitem__(number, handler))
    main.quit_on_signals(lambda: True)
    assert set(handlers) == {signal.SIGTERM}


@pytest.mark.regression
def test_a_stop_signal_before_the_window_exists_stops_like_ctrl_c(monkeypatch):
    """The quit was posted to a window that didn't exist yet and silently skipped: the signal did nothing."""
    import signal

    from bounty_board import __main__ as main

    handlers = {}
    monkeypatch.setattr(main.signal, "signal", lambda number, handler: handlers.__setitem__(number, handler))
    main.quit_on_signals(lambda: False)
    with pytest.raises(KeyboardInterrupt):
        handlers[signal.SIGTERM](signal.SIGTERM, None)


def test_the_finish_update_flag_logs_then_swaps_and_never_takes_the_lock(monkeypatch, tmp_path):
    from pathlib import Path

    from bounty_board.adapters.windows.update_install import FINISH_FLAG

    rec = _Recorder(monkeypatch)
    args = ("--source", "C:/data/updates/0.17.0/app", "--target", "C:/apps/bb", "--wait-pid", "4242")
    with pytest.raises(SystemExit) as stopped:
        rec.run(monkeypatch, tmp_path, FINISH_FLAG, *args, "--from-version", "0.16.1")
    assert stopped.value.code == 0
    assert [c[0] for c in rec.calls] == ["logging", "crash hooks", "finish update"]
    finish = rec.calls[-1]
    assert finish[1:5] == (Path("C:/apps/bb"), Path("C:/data/updates/0.17.0/app"), "0.16.1", 4242)
    assert finish[5] == tmp_path / "updates" / "result.json"


def test_a_failed_swap_exits_with_its_code(monkeypatch, tmp_path):
    from bounty_board.adapters.windows.update_install import FINISH_FLAG

    rec = _Recorder(monkeypatch)
    rec.finish_code = 1
    with pytest.raises(SystemExit) as stopped:
        rec.run(monkeypatch, tmp_path, FINISH_FLAG, "--source", "s", "--target", "t", "--wait-pid", "1")
    assert stopped.value.code == 1


def test_a_crash_in_the_update_helper_is_logged(monkeypatch, tmp_path, caplog):
    from bounty_board import __main__ as main
    from bounty_board.adapters.windows.update_install import FINISH_FLAG

    rec = _Recorder(monkeypatch)
    monkeypatch.setattr(main.update_install, "finish", lambda *a: 1 / 0)
    with caplog.at_level("ERROR", "bounty_board.main"), pytest.raises(SystemExit) as stopped:
        rec.run(monkeypatch, tmp_path, FINISH_FLAG, "--source", "s", "--target", "t", "--wait-pid", "1")
    assert stopped.value.code == 1
    assert any(r.message == "update helper failed" and r.exc_info for r in caplog.records)


def test_the_version_an_update_replaced_reaches_the_window_once(monkeypatch, tmp_path):
    """The built executable takes no ``--updated``: the update helper sets it in the environment."""
    monkeypatch.setenv("BOUNTY_BOARD_UPDATED_FROM", "0.16.1")
    rec = _Recorder(monkeypatch)
    rec.run(monkeypatch, tmp_path)
    assert rec.updated_from == "0.16.1"
    assert "BOUNTY_BOARD_UPDATED_FROM" not in os.environ, "a second window would say it was updated too"


def test_a_normal_start_says_nothing_about_an_update(monkeypatch, tmp_path):
    monkeypatch.delenv("BOUNTY_BOARD_UPDATED_FROM", raising=False)
    rec = _Recorder(monkeypatch)
    rec.run(monkeypatch, tmp_path)
    assert rec.updated_from is None


@pytest.mark.regression
def test_the_window_releases_everything_before_it_closes_and_only_once(monkeypatch, tmp_path):
    """The built app ended with its window, before the ``finally`` after ``ft.run``: nothing was released."""
    rec = _Recorder(monkeypatch)
    rec.close_window_first = True
    calls = rec.run(monkeypatch, tmp_path)
    assert calls[-4:] == ["released by the window", *STOPPED]
    assert calls.count("close") == 1 and calls.count("release") == 1


def test_the_installers_running_mark_is_held_from_start_to_stop(monkeypatch, tmp_path):
    rec = _Recorder(monkeypatch)
    rec.run(monkeypatch, tmp_path)
    assert rec.running == ["hold", "release"]


def test_a_second_launch_never_holds_the_running_mark(monkeypatch, tmp_path):
    rec = _Recorder(monkeypatch, first=False)
    rec.run(monkeypatch, tmp_path)
    assert rec.running == [] and ("show existing",) in rec.calls


@pytest.mark.parametrize("flag", ["--tcg-plus-sign-in", "--read-page"])
def test_a_second_window_never_holds_the_running_mark(monkeypatch, tmp_path, flag):
    rec = _Recorder(monkeypatch)
    with pytest.raises(SystemExit):
        rec.run(monkeypatch, tmp_path, flag)
    assert rec.running == []


class _Box:
    """Records the start-up error box instead of showing it; ``packaged`` makes the run look like the built app."""

    def __init__(self, monkeypatch, packaged: bool = True) -> None:
        from bounty_board import __main__ as main

        self.shown: list[str] = []
        monkeypatch.setattr(main.startup_error, "show", self.shown.append)
        monkeypatch.setattr(main, "host_executable", lambda: Path("bounty-board.exe") if packaged else None)
        monkeypatch.setattr(main, "system_locale_tag", lambda: "es_ES")


def _failing_build(monkeypatch, error: Exception) -> None:
    from bounty_board import __main__ as main

    def broken(*a):
        raise error

    monkeypatch.setattr(main.container, "build", broken)


@pytest.mark.regression
def test_a_database_from_a_newer_version_is_said_in_a_box(monkeypatch, tmp_path):
    """Going back to 0.18.0 after 0.19.0 upgraded the database ended the app without a word."""
    from bounty_board import i18n
    from bounty_board.adapters.sqlite.db import DatabaseTooNewError

    box = _Box(monkeypatch)
    rec = _Recorder(monkeypatch)
    _failing_build(monkeypatch, DatabaseTooNewError({"0015"}))
    try:
        with pytest.raises(DatabaseTooNewError):
            rec.run(monkeypatch, tmp_path)
        assert box.shown == [i18n.t("startup.database_newer")] and "Bounty Board" in box.shown[0]
        assert i18n.language() == "es", "before the settings are read, the system's language is used"
    finally:
        i18n.choose("en")


def test_any_other_start_up_failure_names_the_log_folder(monkeypatch, tmp_path):
    from bounty_board import __main__ as main
    from bounty_board import i18n

    box = _Box(monkeypatch)
    rec = _Recorder(monkeypatch)
    _failing_build(monkeypatch, OSError("database is locked"))
    try:
        with pytest.raises(OSError):
            rec.run(monkeypatch, tmp_path)
        assert box.shown == [i18n.t("startup.failed", log=str(main.paths.log_dir()))]
    finally:
        i18n.choose("en")


def test_a_run_from_source_shows_no_box(monkeypatch, tmp_path):
    box = _Box(monkeypatch, packaged=False)
    rec = _Recorder(monkeypatch)
    _failing_build(monkeypatch, OSError("database is locked"))
    with pytest.raises(OSError):
        rec.run(monkeypatch, tmp_path)
    assert box.shown == []


def test_a_failure_once_the_window_exists_shows_no_box(monkeypatch, tmp_path):
    box = _Box(monkeypatch)
    rec = _Recorder(monkeypatch, window=RuntimeError("no display"))
    with pytest.raises(RuntimeError):
        rec.run(monkeypatch, tmp_path)
    assert box.shown == []
