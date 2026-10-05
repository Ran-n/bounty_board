#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.382239
Revised: 2026/10/04 16:56:03.954767

The Flet window: theme, close-to-tray behaviour, and thread-safe show/quit
hooks for the tray icon and the single-instance listener.
"""

import logging
import threading
from pathlib import Path

import flet as ft

from bounty_board.application.services import AppServices
from bounty_board.domain.preferences import Settings
from bounty_board.ui import themes
from bounty_board.ui.shell import Shell

logger = logging.getLogger("bounty_board.ui.app")

TITLE = "Bounty Board"


class DesktopApp:
    def __init__(self, services: AppServices, start_hidden: bool, icon: Path | None = None) -> None:
        self._s = services
        self._start_hidden = start_hidden
        self._icon = icon
        self._page: ft.Page | None = None
        self._shell: Shell | None = None
        self.ready = threading.Event()

    async def main(self, page: ft.Page) -> None:
        self._page = page
        page.title = TITLE
        self._theme_id = self._s.settings.current.theme
        themes.apply(page, self._theme_id)
        page.on_platform_brightness_change = self._on_brightness_change
        page.padding = 0
        page.window.width, page.window.height = 1180, 820
        page.window.min_width, page.window.min_height = 760, 520
        if self._icon is not None:
            page.window.icon = str(self._icon)
        page.window.prevent_close = True
        page.window.on_event = self._on_window_event

        self._shell = Shell(page, self._s)
        page.add(self._shell.control)
        self._shell.start()
        self._s.scheduler.subscribe(self.request_refresh)
        self._s.settings.subscribe(self._on_settings_change)
        page.window.visible = not self._start_hidden
        page.update()
        self.ready.set()
        logger.info("window ready (hidden=%s)", self._start_hidden)

    def request_refresh(self) -> None:
        """Called from worker threads; the refresh itself runs on the page's event loop."""
        if self._page is not None:
            self._page.run_task(self._refresh)

    def show(self) -> None:
        if self._page is not None:
            self._page.run_task(self._show)

    def quit(self) -> None:
        if self._page is not None:
            self._page.run_task(self._quit)

    async def _refresh(self) -> None:
        if self._shell is not None and self._page is not None:
            self._shell.refresh()
            self._page.update()

    async def _show(self) -> None:
        page = self._page
        page.window.visible = True
        page.window.minimized = False
        page.update()
        await page.window.to_front()

    async def _quit(self) -> None:
        logger.info("quit requested")
        self._page.window.prevent_close = False
        self._page.update()
        await self._page.window.destroy()

    def _on_settings_change(self, settings: Settings) -> None:
        if settings.theme != self._theme_id:
            self._theme_id = settings.theme
            self._retheme()

    def _on_brightness_change(self, _) -> None:
        if themes.get(self._theme_id).follows_system:
            self._retheme()

    def _retheme(self) -> None:
        """Badges and status colours are baked into controls, so the visible tab is rebuilt too."""
        themes.apply(self._page, self._theme_id)
        self._shell.rerender()
        self._page.update()
        logger.info("theme applied: %s", self._theme_id)

    async def _on_window_event(self, e: ft.WindowEvent) -> None:
        if e.type == ft.WindowEventType.CLOSE:
            logger.info("window closed: still running in the tray")
            self._page.window.visible = False
            self._page.update()
