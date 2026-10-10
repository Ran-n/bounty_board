#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.842154
Revised: 2026/10/10 00:27:08.593776

Settings: home location (for distances and the map) and system integration.
"""

import logging
import os

import flet as ft

from bounty_board.application.ports.geocoding import GeocodeError
from bounty_board.application.services import AppServices
from bounty_board.i18n import decimal, t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.settings.fields import saver, section, switch_setting

logger = logging.getLogger("bounty_board.ui.views.settings.place_system")

DEFAULT_KEY = "default"
"""The browser list's option for the Windows default browser (saved as an empty string)."""


def home_section(page: ft.Page, services: AppServices) -> ft.Container:
    home = services.settings.current.home
    field = ft.TextField(
        label=t("settings.home.field"), value=home.label, dense=True, width=320, hint_text=t("settings.home.hint")
    )
    where = ft.Text(_where(services), size=12, color=tk.MUTED)
    set_button = ft.FilledTonalButton(t("settings.home.set"), icon=ft.Icons.MY_LOCATION)
    clear_button = ft.TextButton(t("settings.home.clear"), icon=ft.Icons.CLEAR, disabled=not home.is_set)

    def locate(_) -> None:
        place = (field.value or "").strip()
        if not place:
            field.error = t("settings.home.type_first")
            page.update()
            return
        set_button.disabled = True
        page.update()
        try:
            found = services.geocoding.set_home(place)
        except GeocodeError as ex:
            field.error = t("settings.home.unavailable", error=ex)
        else:
            field.error = None if found else t("settings.home.not_found")
        finally:
            set_button.disabled = False
        where.value = _where(services)
        clear_button.disabled = not services.settings.current.home.is_set
        page.update()

    def clear(_) -> None:
        services.geocoding.clear_home()
        field.value, field.error = "", None
        where.value = _where(services)
        clear_button.disabled = True
        page.update()

    set_button.on_click = locate
    field.on_submit = locate
    clear_button.on_click = clear
    return section(
        t("settings.home.title"),
        ft.Row([field, set_button, clear_button], vertical_alignment=ft.CrossAxisAlignment.START),
        where,
        note=t("settings.home.note"),
    )


def system_section(page: ft.Page, services: AppServices) -> ft.Container:
    def toggle_logon(e) -> None:
        try:
            services.start_at_logon.set(bool(e.control.value))
        except OSError as ex:
            logger.error("changing start at logon failed: %s", ex)
            e.control.value = not e.control.value
            tk.show_message(page, t("settings.system.logon_failed", error=ex), error=True)
            page.update()

    def open_folder(_) -> None:
        try:
            os.startfile(services.data_dir)  # noqa: S606 -- opens Explorer on our own folder
        except OSError as ex:
            tk.show_message(page, t("settings.system.folder_failed", error=ex), error=True)

    return section(
        t("settings.system.title"),
        switch_setting(
            t("settings.system.close_to_tray"),
            services.settings.current.close_to_tray,
            saver(services.settings, "close_to_tray"),
        ),
        ft.Switch(
            label=t("settings.system.start_at_logon"),
            value=services.settings.current.start_at_logon,
            on_change=toggle_logon,
        ),
        *browser_picker(page, services),
        ft.Row([
            ft.Text(str(services.data_dir), size=12, color=tk.MUTED, selectable=True, expand=True),
            ft.TextButton(t("settings.system.open_folder"), icon=ft.Icons.FOLDER_OPEN, on_click=open_folder),
        ]),
        note=t("settings.system.note"),
    )


def browser_picker(page: ft.Page, services: AppServices) -> list[ft.Control]:
    """Which browser opens links: the Windows default first, then the installed ones; a note if the pick is gone."""
    browsers = services.browsers
    installed = browsers.installed()
    saved = services.settings.current.browser
    options = [ft.DropdownOption(key=DEFAULT_KEY, text=t("settings.system.browser_default"))]
    options += [ft.DropdownOption(key=b.key, text=b.name) for b in installed]
    missing = ft.Text(t("settings.system.browser_missing"), size=12, color=tk.MUTED, visible=browsers.missing())

    def pick(e) -> None:
        browsers.choose("" if e.control.value == DEFAULT_KEY else e.control.value)
        missing.visible = browsers.missing()
        page.update()

    picker = ft.Dropdown(
        label=t("settings.system.browser"),
        value=saved if any(b.key == saved for b in installed) else DEFAULT_KEY,
        options=options,
        dense=True,
        width=320,
        on_select=pick,
    )
    return [picker, missing]


def _where(services: AppServices) -> str:
    home = services.settings.current.home
    if not home.is_set:
        return t("settings.home.not_set")
    return f"{home.label} ({decimal(home.latitude, 4)}; {decimal(home.longitude, 4)})"
