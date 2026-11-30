#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:03:55.474813
Revised: 2026/11/21 18:34:26.692315

The real window for desktop tests: the app's own UI, scheduler and tray icon
over the offline world of ``tests.desktop.world`` in a throwaway data folder
(``BOUNTY_BOARD_HOME``), at a fixed size and place and under its own title.
The first start in a folder fills the world and adds one player; later
starts in the same folder reopen it as saved, the way the app does. The
single-instance lock is left out, so a running copy of the app is untouched,
and nothing reaches the network but the map's tiles.

Run as ``python -m tests.desktop.harness``; close the window (or Quit from the
tray) to stop it.
"""

import logging
import os

import flet as ft
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

from bounty_board import i18n
from bounty_board.adapters.system_locale import system_locale_tag
from bounty_board.adapters.windows.icon import write_ico
from bounty_board.adapters.windows.tray import TrayIcon
from bounty_board.bootstrap import container, crash_hooks, paths
from bounty_board.bootstrap.logging_setup import level_from_env, setup_logging
from bounty_board.bootstrap.run_header import log_run_header
from bounty_board.domain.preferences import Settings
from bounty_board.domain.view_state import WindowPlacement
from bounty_board.ui import app
from tests.desktop import remote, world

logger = logging.getLogger("bounty_board.tests.harness")

TITLE = "Bounty Board (desktop test)"
PID_FILE = "harness.pid"
"""The harness's own process ID (the one with the tray icon), written to the data folder at start."""
PLACEMENT = WindowPlacement(width=1180, height=820, left=60, top=40)


def run() -> None:
    if not os.environ.get(paths.HOME_ENV):
        raise SystemExit(f"{paths.HOME_ENV} must point at a throwaway folder")
    home = paths.data_dir()
    (home / PID_FILE).write_text(str(os.getpid()), encoding="utf-8")
    setup_logging(paths.log_dir())
    crash_hooks.install()
    log_run_header(logger, home, level_from_env())
    first_start = not (home / "settings.json").exists()
    built = world.build(home, Ed25519PrivateKey.generate())  # the fake update's signing key: made here, never stored
    tray = None
    try:
        services = built.services
        i18n.configure(system_locale_tag())
        i18n.choose(services.settings.current.language)
        services.settings.subscribe(lambda s: i18n.choose(s.language))
        container.follow_debug_log(services.settings)
        if first_start:
            _first_start(services)
        app.TITLE = TITLE
        desktop = app.DesktopApp(
            services, start_hidden=False, icon=write_ico(home / "icon.ico"), on_loop=crash_hooks.install_asyncio
        )
        tray = TrayIcon(on_open=desktop.show, on_check=services.scheduler.trigger_check, on_quit=desktop.quit)
        services.settings.subscribe(lambda _: tray.relabel())
        tray.start()
        services.scheduler.start()
        services.auto_entries.start()
        logger.info("harness ready (first start: %s)", first_start)
        ft.run(_with_remote(desktop, home), view=ft.AppView.FLET_APP)
    except Exception:
        logger.exception("harness failed")
        raise
    finally:
        if tray is not None:
            tray.stop()
        built.close()
        logger.info("harness stopped")


def _with_remote(desktop: app.DesktopApp, home):
    """The app's own ``main``, then the test-only scroll commands of ``tests.desktop.remote``."""

    async def main(page: ft.Page) -> None:
        await desktop.main(page)
        page.run_task(remote.serve, page, home)

    return main


def _first_start(services) -> None:
    world.fill(services)
    services.settings.update(_fixed_window)
    player = services.players.add()
    services.players.set_field(player.id, "phone_country", "ES")
    services.players.set_field(player.id, "country", "Spain")


def _fixed_window(s: Settings) -> None:
    s.view.window = PLACEMENT


if __name__ == "__main__":
    run()
