#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.821274
Revised: 2026/11/13 19:12:00.765889

Entry point: ``uv run bounty-board`` (or ``python -m bounty_board``).

Options:
  --minimized   start hidden in the tray (used by "start at logon")

The app also starts itself with ``--tcg-plus-sign-in`` to show the TCG+
sign-in window in a process of its own (``adapters.tcg_plus.sign_in_window``),
and with ``--read-page`` to read a ticket page behind a bot wall in a hidden
window (``adapters.page_window``); those copies take no instance lock and
show nothing else. An update runs the new version's copy with
``--finish-update`` (``adapters.windows.update_install``): it logs to the
usual log folder, takes no instance lock either (the app it replaces is
quitting), swaps the app folder and starts the new version.

Shutdown is the same on every path (tray Quit, window destroyed, Ctrl+C,
and SIGTERM or SIGBREAK, which Windows sends on Ctrl+Break and when the
console the app runs in is closed): stop the scheduler, the licence checks
and the tray, close resources, release the instance lock. It runs just
before the window closes (``before_close``): in the built app, closing the
window ends the whole process, so nothing after ``ft.run`` would run there.
The window's socket close is patched first (``adapters.windows.socket_close``)
so a client that drops its connection can't keep Flet from returning.

Logging starts first: crash hooks route errors from any thread or the window's
event loop into the log, and each run opens with a header naming the build
(written before the single-instance check, so a second start that only shows
the first window is in the log too). The last line gives the uptime.
"""

import argparse
import logging
import os
import signal
import sys
import threading
import time
from collections.abc import Callable
from pathlib import Path
from types import FrameType

import flet as ft

from bounty_board.adapters.page_window import READ_PAGE_FLAG, run_reader
from bounty_board.adapters.tcg_plus.sign_in_window import SIGN_IN_FLAG, run_window
from bounty_board.adapters.windows import socket_close, update_install
from bounty_board.adapters.windows.icon import write_ico
from bounty_board.adapters.windows.installed import RunningMark
from bounty_board.adapters.windows.packaged import started_minimized, updated_from
from bounty_board.adapters.windows.single_instance import SingleInstance
from bounty_board.adapters.windows.tray import TrayIcon
from bounty_board.application.updates import RESULT_FILE
from bounty_board.bootstrap import container, crash_hooks, paths
from bounty_board.bootstrap.logging_setup import level_from_env, setup_logging
from bounty_board.bootstrap.run_header import log_run_header
from bounty_board.ui.app import DesktopApp

logger = logging.getLogger("bounty_board.main")


def run() -> None:
    args = _parse_args(sys.argv[1:])
    if args.tcg_plus_sign_in:
        sys.exit(run_window())
    if args.read_page:
        sys.exit(run_reader())
    if args.finish_update:
        sys.exit(finish_update(args))
    started = time.monotonic()
    setup_logging(paths.log_dir())
    crash_hooks.install()
    log_run_header(logger, paths.data_dir(), level_from_env())
    instance = SingleInstance(paths.instance_lock_path())
    if not instance.acquire():
        instance.ask_existing_to_show()
        return
    running = RunningMark()
    running.hold()  # the installer asks for the app to be quit while this is held
    built = tray = None
    done = threading.Event()

    def shutdown() -> None:
        """Stop the tray, close the resources, release the lock; once. The window calls it just before it
        closes: in the built app, closing the window ends the process before ``ft.run`` returns."""
        if done.is_set():
            return
        done.set()
        if tray is not None:
            tray.stop()
        if built is not None:
            built.close()
        instance.release()
        running.release()
        logger.info("Bounty Board stopped after %s", uptime(time.monotonic() - started))

    try:
        built = container.build(paths.data_dir(), paths.db_path(), paths.settings_path())
        services = built.services
        services.start_at_logon.sync()
        app = DesktopApp(
            services,
            start_hidden=args.minimized or started_minimized(),
            updated_from=updated_from(),
            icon=write_ico(paths.data_dir() / "icon.ico"),
            on_loop=crash_hooks.install_asyncio,
            before_close=shutdown,
        )
        tray = TrayIcon(on_open=app.show, on_check=services.scheduler.trigger_check, on_quit=app.quit)
        services.settings.subscribe(lambda _: tray.relabel())  # after the language listener the container set up
        quit_on_signals(app.quit)
        instance.listen(app.show)
        tray.start()
        services.scheduler.start()
        services.licence_checks.start()
        logger.info("Bounty Board started")
        socket_close.install()
        ft.run(app.main, view=ft.AppView.FLET_APP_HIDDEN)
    except KeyboardInterrupt:
        logger.info("interrupted")
    except Exception:
        logger.exception("fatal error")
        raise
    finally:
        shutdown()


def finish_update(args: argparse.Namespace) -> int:
    """The update helper: logging first, then the swap (it never returns an error unlogged)."""
    setup_logging(paths.log_dir())
    crash_hooks.install()
    logger.info("update helper started (pid %d)", os.getpid())
    try:
        return update_install.finish(
            Path(args.target), Path(args.source), args.from_version, args.wait_pid, paths.updates_dir() / RESULT_FILE
        )
    except Exception:
        logger.exception("update helper failed")
        return 1


STOP_SIGNALS = ("SIGTERM", "SIGBREAK")
"""Signals that quit the app the way the tray's Quit does; SIGBREAK exists only on Windows."""


def quit_on_signals(quit_app: Callable[[], bool]) -> None:
    """Make each of ``STOP_SIGNALS`` this platform has call ``quit_app``, so the usual cleanup runs; when it has
    no window to close yet (still starting), stop the way Ctrl+C does."""

    def handle(number: int, _frame: FrameType | None) -> None:
        logger.info("%s received: quitting", signal.Signals(number).name)
        if not quit_app():
            raise KeyboardInterrupt

    for name in STOP_SIGNALS:
        if (number := getattr(signal, name, None)) is not None:
            signal.signal(number, handle)


def uptime(seconds: float) -> str:
    """``38 s`` under a minute, ``14 min`` under an hour, else ``2 h 14 min``."""
    whole = int(seconds)
    if whole < 60:
        return f"{whole} s"
    hours, minutes = divmod(whole // 60, 60)
    return f"{hours} h {minutes} min" if hours else f"{minutes} min"


def _parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(prog="bounty-board", description="Watch official card game events.")
    parser.add_argument("--minimized", action="store_true", help="start hidden in the tray")
    parser.add_argument(SIGN_IN_FLAG, action="store_true", help=argparse.SUPPRESS)
    parser.add_argument(READ_PAGE_FLAG, action="store_true", help=argparse.SUPPRESS)
    parser.add_argument(update_install.FINISH_FLAG, action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--source", help=argparse.SUPPRESS)
    parser.add_argument("--target", help=argparse.SUPPRESS)
    parser.add_argument("--wait-pid", type=int, default=0, help=argparse.SUPPRESS)
    parser.add_argument("--from-version", default="unknown", help=argparse.SUPPRESS)
    return parser.parse_args(argv)


if __name__ == "__main__":
    run()
