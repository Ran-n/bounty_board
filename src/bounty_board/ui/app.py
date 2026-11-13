#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.382239
Revised: 2026/11/13 14:04:25.323948

The Flet window: theme, language (the whole window is rebuilt when it
changes), close behaviour (quit, or hide to the tray when the
"close to tray" setting is on), the header's Hide to tray button (hides
whatever that setting says), window placement and tab filters restored at
start and saved on the way out, and thread-safe show/hide/quit hooks for the
tray icon, the header and the single-instance listener.

Until the app is licensed the window holds the licence screen
(``views.licence``) instead of the tabs, and is shown even when started
hidden in the tray, since nothing works meanwhile. A licence that stops
holding while the app runs (revoked, expired, 30 days offline) brings the
licence screen back; a key activated there, or the licence confirmed, brings
the tabs back and lets the scheduler run what waited.

The first start after an update says "Updated to <version>" once; one after an
update that failed (the old version was put back) says why. Either way what
earlier updates left behind is deleted in the background.
"""

import asyncio
import logging
import threading
from collections.abc import Awaitable, Callable
from dataclasses import replace
from pathlib import Path

import flet as ft

from bounty_board import i18n
from bounty_board.application.services import AppServices
from bounty_board.domain.preferences import Settings, WindowPlacement
from bounty_board.ui import themes
from bounty_board.ui.monitors import Monitors, connected_monitors, is_on_screen
from bounty_board.ui.shell import Shell
from bounty_board.ui.views.licence import LicenceScreen
from bounty_board.ui.views.settings.updates import announce_update

logger = logging.getLogger("bounty_board.ui.app")

TITLE = "Bounty Board"
MIN_WIDTH, MIN_HEIGHT = 760, 520
PLACEMENT_EVENTS = {
    ft.WindowEventType.RESIZED,
    ft.WindowEventType.MOVED,
    ft.WindowEventType.MAXIMIZE,
    ft.WindowEventType.UNMAXIMIZE,
}


class DesktopApp:
    def __init__(
        self,
        services: AppServices,
        start_hidden: bool,
        icon: Path | None = None,
        on_loop: Callable[[asyncio.AbstractEventLoop], None] | None = None,
        monitors: Monitors = connected_monitors,
        updated_from: str | None = None,
        before_close: Callable[[], None] = lambda: None,
    ) -> None:
        """``on_loop`` gets the window's event loop as soon as it runs (the crash hooks log its failures);
        ``monitors`` lists the connected screens (injected so tests need no real ones); ``updated_from`` is the
        version an update just replaced (this is the new one's first start); ``before_close`` releases
        everything just before the window closes when quitting (the built app's process ends with it)."""
        self._updated_from = updated_from
        self._before_close = before_close
        self._monitors = monitors
        self._s = services
        self._on_loop = on_loop
        self._start_hidden = start_hidden
        self._icon = icon
        self._page: ft.Page | None = None
        self._shell: Shell | None = None
        self._licence_screen: LicenceScreen | None = None
        self._placement = WindowPlacement()
        self._quitting = False
        self.ready = threading.Event()

    async def main(self, page: ft.Page) -> None:
        if self._on_loop is not None:
            self._on_loop(asyncio.get_running_loop())
        self._page = page
        page.title = TITLE
        self._theme_id = self._s.settings.current.theme
        themes.apply(page, self._theme_id)
        self._language = i18n.language()
        page.locale_configuration = _locales(self._language)
        page.on_platform_brightness_change = self._on_brightness_change
        page.padding = 0
        self._restore_placement(page.window)
        if self._icon is not None:
            page.window.icon = str(self._icon)
        page.window.prevent_close = True
        page.window.on_event = self._on_window_event

        licensed = self._s.licence.status().licensed
        if licensed:
            self._open_shell()
        else:
            self._open_licence_screen()
        self._s.scheduler.subscribe(self.request_refresh)
        self._s.installs.subscribe(self.request_refresh)
        self._s.licence_checks.subscribe(lambda _status: self._post(self._apply_licence))
        self._s.settings.subscribe(self._on_settings_change)
        hidden = self._start_hidden and licensed
        if self._start_hidden and not licensed:
            logger.info("started for the tray, but not licensed: showing the licence screen")
        page.window.visible = not hidden
        announce_update(page, self._s, self._updated_from)
        page.update()
        self.ready.set()
        logger.info("window ready (hidden=%s, licensed=%s)", hidden, licensed)

    def _open_shell(self) -> None:
        self._licence_screen = None
        self._shell = Shell(self._page, self._s, on_hide=self.hide, on_quit=self.quit)
        self._page.controls = [self._shell.control]
        self._shell.start()

    def _open_licence_screen(self) -> None:
        self._shell = None
        self._licence_screen = LicenceScreen(self._page, self._s, on_licensed=self._unlock)
        self._page.controls = [self._licence_screen.control]

    def _unlock(self) -> None:
        """A key was activated, or the licence confirmed: the tabs come back and waiting work runs."""
        logger.info("licensed: opening the tabs")
        self._open_shell()
        self._page.update()
        self._s.scheduler.resume()

    async def _apply_licence(self) -> None:
        """The background check changed the licence's outcome: follow it."""
        licensed = self._s.licence.status().licensed
        if licensed and self._shell is None:
            self._unlock()
        elif not licensed and self._shell is not None:
            logger.warning("the licence no longer holds: showing the licence screen")
            self._persist()  # the tabs' filters and the open tab, as they are now
            self._open_licence_screen()
            self._page.window.visible = True  # alerts stopped: say why, even from the tray
            self._page.update()

    def request_refresh(self) -> None:
        """Called from worker threads; the refresh itself runs on the page's event loop."""
        self._post(self._refresh)

    def show(self) -> None:
        self._post(self._show)

    def hide(self) -> None:
        """Tuck the window away into the tray; the app keeps running and alerting."""
        self._post(self._hide)

    def quit(self) -> bool:
        """Close the window the way the tray's Quit does; False when there is no window to close (not open yet,
        or already gone)."""
        return self._post(self._quit)

    def _post(self, handler: Callable[[], Awaitable[None]]) -> bool:
        """Run ``handler`` on the page's event loop, unless the window is gone or going (its session is destroyed);
        whether it was handed over."""
        if self._page is None or self._quitting:
            logger.debug("%s skipped: no window", handler.__name__)
            return False
        try:
            self._page.run_task(handler)
        except RuntimeError as ex:  # the window closed between the check above and this call
            logger.info("%s skipped: window already closed (%s)", handler.__name__, ex)
            return False
        return True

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

    async def _hide(self) -> None:
        """Save the window's state, then hide it; a failed save is logged and the window still hides."""
        self._persist()
        logger.info("window hidden to the tray")
        self._page.window.visible = False
        self._page.update()

    async def _quit(self) -> None:
        if self._quitting:
            return
        self._quitting = True
        logger.info("quit requested")
        self._persist()
        try:
            self._before_close()
        except Exception:  # the window must still close: what failed is logged
            logger.exception("releasing resources before closing failed")
        self._page.window.prevent_close = False
        self._page.update()
        try:
            await self._page.window.destroy()
        except RuntimeError as ex:  # the built app: its session ends as the window goes, before destroy answers
            logger.info("window closed (%s)", ex)

    def _restore_placement(self, window: ft.Window) -> None:
        saved = self._s.settings.current.view.window
        self._placement = replace(saved)
        window.min_width, window.min_height = MIN_WIDTH, MIN_HEIGHT
        window.width = max(saved.width, MIN_WIDTH)
        window.height = max(saved.height, MIN_HEIGHT)
        if saved.left is not None and saved.top is not None:
            if self._on_a_monitor(saved, window.width, window.height):
                window.left, window.top = saved.left, saved.top
            else:
                logger.warning(
                    "saved window position (%s, %s) is on no monitor: using the default", saved.left, saved.top
                )
                self._placement.left = self._placement.top = None
        window.maximized = saved.maximized

    def _on_a_monitor(self, saved: WindowPlacement, width: float, height: float) -> bool:
        """Whether the remembered position is mostly on a connected screen; unknown screens count as yes."""
        screens = self._monitors()
        return not screens or is_on_screen(saved.left, saved.top, width, height, screens)

    def _track_placement(self, window: ft.Window) -> None:
        """Remember the normal (unmaximized) size and position, plus whether the window is maximized."""
        self._placement.maximized = bool(window.maximized)
        if window.maximized or window.minimized:
            return
        if window.width and window.height:
            self._placement.width, self._placement.height = window.width, window.height
        if window.left is not None and window.top is not None:
            self._placement.left, self._placement.top = window.left, window.top

    def _persist(self) -> None:
        """Save window placement, the open tab and every tab's filters in one write."""

        def change(s: Settings) -> None:
            s.view.window = self._placement
            if self._shell is not None:
                self._shell.save_into(s)

        try:
            self._s.settings.update(change)
        except OSError as ex:
            logger.error("could not save the window state: %s", ex)
        except Exception:  # a bug must not stop the window hiding or the app quitting
            logger.exception("could not save the window state")

    def _on_settings_change(self, settings: Settings) -> None:
        if settings.theme != self._theme_id:
            self._theme_id = settings.theme
            self._retheme()
        if i18n.language() != self._language:
            self._language = i18n.language()
            self._relabel()

    def _on_brightness_change(self, _) -> None:
        if themes.get(self._theme_id).follows_system:
            self._retheme()

    def _retheme(self) -> None:
        """Badges and status colours are baked into controls, so the visible tab (or licence screen) is rebuilt."""
        themes.apply(self._page, self._theme_id)
        if self._shell is not None:
            self._shell.rerender()
        else:
            self._open_licence_screen()
        self._page.update()
        logger.info("theme applied: %s", self._theme_id)

    def _relabel(self) -> None:
        """Every label is baked into controls, so the whole window is rebuilt; filters and tab come from settings."""
        self._persist()  # the new window is built from settings: save the camera and filters as they are now
        self._page.locale_configuration = _locales(self._language)
        if self._shell is not None:
            self._open_shell()
        else:
            self._open_licence_screen()
        self._page.update()
        logger.info("language applied: %s", self._language)

    async def _on_window_event(self, e: ft.WindowEvent) -> None:
        if e.type in PLACEMENT_EVENTS:
            self._track_placement(self._page.window)
        elif e.type == ft.WindowEventType.CLOSE:
            if not self._s.settings.current.close_to_tray:
                await self._quit()
                return
            logger.info("window closed: still running in the tray")
            await self._hide()


def _locales(language: str) -> ft.LocaleConfiguration:
    """Flet's own texts (date picker, tooltips) in the app's language."""
    return ft.LocaleConfiguration(
        supported_locales=[ft.Locale(code) for code in i18n.LANGUAGES], current_locale=ft.Locale(language)
    )
