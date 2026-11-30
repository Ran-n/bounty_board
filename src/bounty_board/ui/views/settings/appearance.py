#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.607620
Revised: 2026/11/15 02:47:41.464855

Settings: language (with flags) and colour theme, picked from swatches. Applies immediately.
"""

import flet as ft

from bounty_board import i18n
from bounty_board.application.services import AppServices
from bounty_board.i18n import t
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.themes import Palette, Theme
from bounty_board.ui.views.phone_country import flag_image
from bounty_board.ui.views.settings.fields import save_from_event, saver, section

SYSTEM_KEY = "system"
"""Dropdown key of the "follow the system" choice (saved as ``i18n.SYSTEM``)."""


def appearance_section(services: AppServices) -> ft.Container:
    selected = themes.get(services.settings.current.theme).id
    save = saver(services.settings, "theme")
    swatches: list[ft.Control] = [
        _swatch(theme, theme.id == selected, lambda e, theme_id=theme.id: save_from_event(save, theme_id, e))
        for theme in themes.THEMES.values()
    ]
    return section(
        t("settings.appearance.title"),
        language_picker(services),
        ft.Row(swatches, wrap=True, spacing=10, run_spacing=10),
        note=t("settings.appearance.note"),
    )


def language_picker(services: AppServices) -> ft.Dropdown:
    """The app's language, saved in the settings; "System" follows Windows (shown with the language it gives)."""
    system = i18n.system_language()
    label = t("settings.language.system", language=i18n.LANGUAGES[system])
    options = [ft.DropdownOption(key=SYSTEM_KEY, text=label, leading_icon=_language_flag(system))]
    options += [
        ft.DropdownOption(key=code, text=name, leading_icon=_language_flag(code))
        for code, name in i18n.LANGUAGES.items()
    ]
    current = services.settings.current.language
    value = current if current in i18n.LANGUAGES else SYSTEM_KEY
    save = saver(services.settings, "language")

    def pick(e) -> None:
        chosen = e.control.value

        def restore() -> None:
            e.control.value = value
            e.control.update()

        save_from_event(save, i18n.SYSTEM if chosen == SYSTEM_KEY else chosen, e, restore)

    return ft.Dropdown(
        label=t("settings.language.label"),
        value=value,
        leading_icon=_language_flag(system if value == SYSTEM_KEY else value),
        options=options,
        dense=True,
        width=260,
        on_select=pick,
    )


def _language_flag(code: str) -> ft.Control:
    """The flag shown next to a language in the picker (globe when the language has none)."""
    return flag_image(i18n.FLAGS.get(code, ""))


def _swatch(theme: Theme, selected: bool, on_click) -> ft.OutlinedButton:
    """One theme's choice: a button (the keyboard reaches it), outlined in the primary colour when chosen."""
    previews = [p for p in (theme.dark, theme.light) if p is not None]
    return tk.plain_button(
        ft.Column(
            [
                ft.Row([_preview(p) for p in previews], spacing=4, alignment=ft.MainAxisAlignment.CENTER),
                ft.Text(theme.label, size=12, text_align=ft.TextAlign.CENTER),
            ],
            spacing=6,
            horizontal_alignment=ft.CrossAxisAlignment.CENTER,
        ),
        on_click,
        t("settings.theme.selected", theme=theme.label) if selected else t("settings.theme.use", theme=theme.label),
        side=ft.BorderSide(2, ft.Colors.PRIMARY) if selected else tk.CARD_EDGE,
        radius=10,
        padding=8,
        width=170,
    )


def _preview(p: Palette) -> ft.Container:
    dots: list[ft.Control] = [
        ft.Container(width=10, height=10, border_radius=5, bgcolor=c) for c in (p.primary, p.green, p.yellow, p.red)
    ]
    parts: list[ft.Control] = [
        ft.Container(height=6, width=44, border_radius=3, bgcolor=p.fg_dim),
        ft.Row(dots, spacing=2),
    ]
    return ft.Container(
        content=ft.Column(parts, spacing=6),
        bgcolor=p.bg,
        border=ft.Border.all(1, p.outline),
        border_radius=6,
        padding=6,
    )
