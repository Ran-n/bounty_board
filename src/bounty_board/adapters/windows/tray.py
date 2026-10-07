#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.185927
Revised: 2026/10/07 10:03:58.517622

System tray icon with Open / Check now / Quit, on its own thread. The menu
reads its labels each time it opens, so it follows a language change.
"""

import logging
import threading
from collections.abc import Callable

import pystray

from bounty_board.adapters.windows.icon import draw_icon
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.adapters.windows.tray")


class TrayIcon:
    def __init__(self, on_open: Callable[[], None], on_check: Callable[[], None], on_quit: Callable[[], None]) -> None:
        menu = pystray.Menu(
            pystray.MenuItem(lambda _: t("tray.open"), lambda: on_open(), default=True),
            pystray.MenuItem(lambda _: t("tray.check"), lambda: on_check()),
            pystray.Menu.SEPARATOR,
            pystray.MenuItem(lambda _: t("tray.quit"), lambda: on_quit()),
        )
        self._icon = pystray.Icon("bounty_board", draw_icon(64), "Bounty Board", menu)
        self._thread: threading.Thread | None = None

    def start(self) -> None:
        self._thread = threading.Thread(target=self._icon.run, name="bounty-board-tray", daemon=True)
        self._thread.start()
        logger.info("tray icon started")

    def set_tooltip(self, text: str) -> None:
        self._icon.title = text[:120]

    def stop(self) -> None:
        self._icon.stop()
        if self._thread is not None:
            self._thread.join(timeout=5)
            if self._thread.is_alive():
                logger.error("tray thread did not stop")
        logger.info("tray icon stopped")
