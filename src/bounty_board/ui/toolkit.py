#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.749231
Revised: 2026/10/04 16:56:04.328135

Small shared widgets and helpers used across views.
"""

import logging

import flet as ft

from bounty_board.ui import themes

logger = logging.getLogger("bounty_board.ui.toolkit")

MUTED = ft.Colors.ON_SURFACE_VARIANT


def color(role: str) -> str:
    """Status colour from the active theme: new, changed, soon, info, removed, danger, accent."""
    return themes.active().role(role)


def badge(text: str, role: str | None = None, tooltip: str | None = None) -> ft.Container:
    """A small label; ``role`` fills it with that status colour, otherwise it is neutral."""
    return ft.Container(
        content=ft.Text(text, size=11, weight=ft.FontWeight.BOLD, color=themes.active().on_role if role else None),
        bgcolor=color(role) if role else ft.Colors.SURFACE_CONTAINER_HIGHEST,
        padding=ft.Padding.symmetric(horizontal=7, vertical=2),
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
            content=ft.Text(text, color=palette.on_role if error else palette.bg),
            bgcolor=palette.red if error else palette.fg,
            duration=6000 if error else 3500,
        )
    )


def open_url(page: ft.Page, url: str) -> None:
    async def launch() -> None:
        await page.launch_url(url)

    logger.debug("opening %s", url)
    page.run_task(launch)
