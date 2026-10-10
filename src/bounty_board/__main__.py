#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.821274
Revised: 2026/10/10 14:08:45.119669

Entry point: ``uv run bounty-board`` (or ``python -m bounty_board``).

Options:
  --minimized   start hidden in the tray (used by "start at logon")

The app also starts itself with ``--tcg-plus-sign-in`` to show the TCG+
sign-in window in a process of its own (``adapters.tcg_plus.sign_in_window``);
that copy takes no instance lock and shows nothing else.

Shutdown is the same on every path (tray Quit, window destroyed, Ctrl+C):
stop the scheduler and tray, close resources, release the instance lock.
The window's socket close is patched first (``adapters.windows.socket_close``)
so a client that drops its connection can't keep Flet from returning.
"""

import argparse
import logging
import sys

import flet as ft

from bounty_board.adapters.tcg_plus.sign_in_window import SIGN_IN_FLAG, run_window
from bounty_board.adapters.windows import socket_close
from bounty_board.adapters.windows.icon import write_ico
from bounty_board.adapters.windows.single_instance import SingleInstance
from bounty_board.adapters.windows.tray import TrayIcon
from bounty_board.bootstrap import container, paths
from bounty_board.bootstrap.logging_setup import setup_logging
from bounty_board.ui.app import DesktopApp

logger = logging.getLogger("bounty_board.main")


def run() -> None:
    args = _parse_args(sys.argv[1:])
    if args.tcg_plus_sign_in:
        sys.exit(run_window())
    setup_logging(paths.log_dir())
    instance = SingleInstance(paths.instance_lock_path())
    if not instance.acquire():
        instance.ask_existing_to_show()
        return
    built = tray = None
    try:
        built = container.build(paths.data_dir(), paths.db_path(), paths.settings_path())
        services = built.services
        services.start_at_logon.sync()
        app = DesktopApp(services, start_hidden=args.minimized, icon=write_ico(paths.data_dir() / "icon.ico"))
        tray = TrayIcon(on_open=app.show, on_check=services.scheduler.trigger_check, on_quit=app.quit)
        services.settings.subscribe(lambda _: tray.relabel())  # after the language listener the container set up
        instance.listen(app.show)
        tray.start()
        services.scheduler.start()
        logger.info("Bounty Board started")
        socket_close.install()
        ft.run(app.main, view=ft.AppView.FLET_APP_HIDDEN)
    except KeyboardInterrupt:
        logger.info("interrupted")
    except Exception:
        logger.exception("fatal error")
        raise
    finally:
        if tray is not None:
            tray.stop()
        if built is not None:
            built.close()
        instance.release()
        logger.info("Bounty Board stopped")


def _parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(prog="bounty-board", description="Watch official card game events.")
    parser.add_argument("--minimized", action="store_true", help="start hidden in the tray")
    parser.add_argument(SIGN_IN_FLAG, action="store_true", help=argparse.SUPPRESS)
    return parser.parse_args(argv)


if __name__ == "__main__":
    run()
