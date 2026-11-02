#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.749231
Revised: 2026/11/02 08:41:03.401190

Small shared widgets and helpers used across views.
"""

import logging
from collections.abc import Callable
from urllib.parse import urlsplit

import flet as ft

from bounty_board.application.browsers import Browsers
from bounty_board.application.failures import os_failure_text
from bounty_board.application.ports.browsers import BrowserLaunchError
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.store_entries import Area
from bounty_board.domain.preferences import Settings
from bounty_board.domain.web_links import is_web_link
from bounty_board.i18n import t
from bounty_board.ui import themes

logger = logging.getLogger("bounty_board.ui.toolkit")

MUTED = ft.Colors.ON_SURFACE_VARIANT


def color(role: str) -> str:
    """Status colour from the active theme: new, changed, soon, info, removed, danger, accent."""
    return themes.active().role(role)


def coloured_button(background: str, foreground: str) -> ft.ButtonStyle:
    """A button in its own colours that still dims when disabled (Material's own disabled look).

    ``bgcolor``/``color`` set straight on a button are one fixed colour for every state in Flet 0.85, so a
    disabled button would look enabled.
    """
    return ft.ButtonStyle(
        bgcolor={
            ft.ControlState.DISABLED: ft.Colors.with_opacity(0.12, ft.Colors.ON_SURFACE),
            ft.ControlState.DEFAULT: background,
        },
        color={
            ft.ControlState.DISABLED: ft.Colors.with_opacity(0.38, ft.Colors.ON_SURFACE),
            ft.ControlState.DEFAULT: foreground,
        },
    )


def badge(text: str, role: str | None = None, tooltip: str | None = None) -> ft.Container:
    """A small label; ``role`` makes it a tonal status badge (tint + readable status text), otherwise neutral."""
    palette = themes.active()
    return ft.Container(
        content=ft.Text(text, size=11, weight=ft.FontWeight.BOLD, color=palette.ink(role) if role else MUTED),
        bgcolor=palette.tint(role) if role else ft.Colors.SURFACE_CONTAINER_HIGHEST,
        padding=ft.Padding.symmetric(horizontal=7, vertical=2),
        border_radius=6,
        tooltip=tooltip,
    )


def tag(text: str, tooltip: str | None = None) -> ft.Container:
    """An outlined category label (the tournament type): no status colour, so it never reads as NEW or CHANGED."""
    return ft.Container(
        content=ft.Text(text, size=11, weight=ft.FontWeight.BOLD),
        border=ft.Border.all(1, ft.Colors.ON_SURFACE_VARIANT),
        padding=ft.Padding.symmetric(horizontal=6, vertical=1),
        border_radius=6,
        tooltip=tooltip,
    )


def section_title(text: str) -> ft.Text:
    return ft.Text(text.upper(), size=12, weight=ft.FontWeight.W_600, color=MUTED)


def empty_state(text: str, icon: ft.IconData = ft.Icons.INBOX_OUTLINED) -> ft.Container:
    return ft.Container(
        content=ft.Column(
            [ft.Icon(icon, size=40, color=MUTED), ft.Text(text, color=MUTED)],
            horizontal_alignment=ft.CrossAxisAlignment.CENTER,
        ),
        alignment=ft.Alignment.CENTER,
        padding=40,
    )


def show_message(page: ft.Page, text: str, error: bool = False) -> None:
    """Fresh SnackBar every time: an already-shown one stops repainting after a while (Flet 0.85).

    Colours are literal palette values because SnackBar ignores custom ColorScheme roles.
    """
    if error:
        logger.warning("shown to user: %s", text)
    palette = themes.active()
    page.show_dialog(
        ft.SnackBar(
            content=ft.Text(text, color=palette.on(palette.red) if error else palette.bg),
            bgcolor=palette.red if error else palette.fg,
            duration=6000 if error else 3500,
        )
    )


def map_not_wired(_place: object) -> None:
    """Default for a view's ``show_on_map`` when nothing is wired: every Map button belongs to the in-app Map tab,
    so with none to focus the press is logged and does nothing, never a silent trip to Google Maps."""
    logger.warning("a Map button was pressed but the view has no Map tab to show it on")


class SaveFailed(Exception):
    """The settings file could not be written; ``text`` says so in words for the user (the details are logged)."""

    def __init__(self, text: str) -> None:
        super().__init__(text)
        self.text = text


def update_settings(settings: SettingsRepository, change: Callable[[Settings], None]) -> None:
    """Save a settings change; a failed write is logged and raised as ``SaveFailed`` with its translated text."""
    try:
        settings.update(change)
    except OSError as ex:
        logger.error("could not save the settings: %s", ex)
        raise SaveFailed(t("settings.save_error", error=os_failure_text(ex))) from ex


def save_settings(page: ft.Page, settings: SettingsRepository, change: Callable[[Settings], None]) -> bool:
    """``update_settings`` for a handler with no field to show the error on: a failure is shown as a message.

    Returns whether it was saved, so the handler can put its control back to the saved value.
    """
    try:
        update_settings(settings, change)
    except SaveFailed as ex:
        show_message(page, ex.text, error=True)
        return False
    return True


class FailureNotice:
    """Tells the user about a failure that repeats on every redraw once, not on each one: it speaks again only
    after a success in between."""

    def __init__(self, page: ft.Page) -> None:
        self._page = page
        self._shown = False

    def failed(self, text: str) -> None:
        if not self._shown:
            self._shown = True
            show_message(self._page, text, error=True)

    def succeeded(self) -> None:
        self._shown = False


def app_area(page: ft.Page) -> Area | None:
    """Where the app's window is, to open a window of the app's own over it; ``None`` when Flet doesn't say."""
    w = page.window
    if None in (w.left, w.top, w.width, w.height):
        return None
    return Area(int(w.left), int(w.top), int(w.width), int(w.height))


def link_origin(url: str) -> str:
    """``scheme://host`` of a link for the logs; never the path or query (map links carry venue addresses)."""
    try:
        parts = urlsplit(url)
        host = parts.hostname
    except ValueError:
        return "<unparsable link>"
    return f"{parts.scheme or '?'}://{host or '?'}"


def open_url(page: ft.Page, browsers: Browsers, url: str) -> None:
    """Open ``url`` in the browser picked in Settings, or the Windows default (also when the picked one fails)."""

    async def launch() -> None:
        await page.launch_url(url)

    if not is_web_link(
        url
    ):  # scraped links: "-flag", "file:", "ms-settings:"... must reach neither a browser nor Windows
        logger.warning("refused to open a link that is not a web address: %s", link_origin(url))
        show_message(page, t("common.link_refused"), error=True)
        return
    logger.debug("opening a link on %s", link_origin(url))
    try:
        if browsers.open(url):
            return
    except BrowserLaunchError as ex:
        logger.error("could not open a link on %s in the chosen browser: %s", link_origin(url), ex)
        show_message(page, t("common.browser_failed", browser=ex.browser), error=True)
    page.run_task(launch)


def show_picture(page: ft.Page, browsers: Browsers, url: str, caption: str, src: str) -> None:
    """Big in-app view of one picture (``src``: its saved copy or ``url``): scroll or pinch to zoom, drag to pan."""
    width = (getattr(page, "width", None) or 1000) * 0.85
    height = (getattr(page, "height", None) or 800) * 0.75
    logger.debug("showing picture %s", url)
    page.show_dialog(
        ft.AlertDialog(
            title=ft.Text(caption, size=14, weight=ft.FontWeight.W_600),
            content=ft.InteractiveViewer(
                content=ft.Image(src=src, width=width, height=height, fit=ft.BoxFit.CONTAIN),
                max_scale=5,
                min_scale=1,
            ),
            actions=[
                ft.TextButton(
                    t("common.open_in_browser"),
                    icon=ft.Icons.OPEN_IN_NEW,
                    on_click=lambda _: open_url(page, browsers, url),
                ),
                ft.FilledTonalButton(t("common.close"), on_click=lambda _: page.pop_dialog()),
            ],
            inset_padding=24,
        )
    )


def copy_to_clipboard(page: ft.Page, text: str, what: str) -> None:
    """Put ``text`` on the clipboard and say so; ``what`` names it ("Email") in the message."""

    async def copy() -> None:
        await ft.Clipboard().set(text)

    page.run_task(copy)
    show_message(page, t("common.copied", what=what))
