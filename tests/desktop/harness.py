#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:03:55.474813
Revised: 2026/10/08 13:03:55.474813

The real window for desktop tests: the app's own container and UI on a
throwaway data folder (``BOUNTY_BOARD_HOME``), opened on the Players tab
with one player, at a fixed size and place and under its own title. The
scheduler, tray and single-instance lock are left out, so nothing reaches
the network and a running copy of the app is untouched.

Run as ``python -m tests.desktop.harness``; close the window to stop it.
"""

import logging
import os

import flet as ft

from bounty_board.bootstrap import container, paths
from bounty_board.bootstrap.logging_setup import setup_logging
from bounty_board.domain.preferences import Settings, WindowPlacement
from bounty_board.ui import app

logger = logging.getLogger("bounty_board.tests.harness")

TITLE = "Bounty Board (desktop test)"
PLACEMENT = WindowPlacement(width=1180, height=820, left=60, top=40)


def run() -> None:
    if not os.environ.get(paths.HOME_ENV):
        raise SystemExit(f"{paths.HOME_ENV} must point at a throwaway folder")
    setup_logging(paths.log_dir())
    built = container.build(paths.data_dir(), paths.db_path(), paths.settings_path())
    try:
        services = built.services
        services.settings.update(_english_on_players)
        player = services.players.add()
        services.players.set_field(player.id, "phone_country", "ES")
        services.players.set_field(player.id, "country", "Spain")
        app.TITLE = TITLE
        logger.info("harness ready")
        ft.run(app.DesktopApp(services, start_hidden=False).main, view=ft.AppView.FLET_APP)
    finally:
        built.close()


def _english_on_players(s: Settings) -> None:
    s.language = "en"
    s.view.tab = "players"
    s.view.window = PLACEMENT


if __name__ == "__main__":
    run()
