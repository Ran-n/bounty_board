#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.607620
Revised: 2026/10/04 16:56:03.033753

Settings: colour theme, picked from swatches. Applies immediately.
"""

import flet as ft

from bounty_board.application.services import AppServices
from bounty_board.ui import themes
from bounty_board.ui.themes import Palette, Theme
from bounty_board.ui.views.settings.fields import saver, section


def appearance_section(services: AppServices) -> ft.Container:
    selected = themes.get(services.settings.current.theme).id
    save = saver(services.settings, "theme")
    swatches = [_swatch(t, t.id == selected, lambda _, theme_id=t.id: save(theme_id)) for t in themes.THEMES.values()]
    return section(
        "Appearance",
        ft.Row(swatches, wrap=True, spacing=10, run_spacing=10),
        note="Themes with both a light and a dark palette follow the Windows light/dark setting.",
    )


def _swatch(theme: Theme, selected: bool, on_click) -> ft.Container:
    previews = [p for p in (theme.dark, theme.light) if p is not None]
    return ft.Container(
        content=ft.Column(
            [
                ft.Row([_preview(p) for p in previews], spacing=4, alignment=ft.MainAxisAlignment.CENTER),
                ft.Text(theme.label, size=12, text_align=ft.TextAlign.CENTER),
            ],
            spacing=6,
            horizontal_alignment=ft.CrossAxisAlignment.CENTER,
        ),
        width=170,
        padding=8,
        border_radius=10,
        border=ft.Border.all(2 if selected else 1, ft.Colors.PRIMARY if selected else ft.Colors.OUTLINE_VARIANT),
        tooltip=f"{theme.label} (selected)" if selected else f"Use {theme.label}",
        on_click=on_click,
        ink=True,
    )


def _preview(p: Palette) -> ft.Container:
    dots = [
        ft.Container(width=10, height=10, border_radius=5, bgcolor=c) for c in (p.primary, p.green, p.yellow, p.red)
    ]
    return ft.Container(
        content=ft.Column(
            [ft.Container(height=6, width=44, border_radius=3, bgcolor=p.fg_dim), ft.Row(dots, spacing=2)],
            spacing=6,
        ),
        bgcolor=p.bg,
        border=ft.Border.all(1, p.outline),
        border_radius=6,
        padding=6,
    )
