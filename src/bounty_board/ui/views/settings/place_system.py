#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.842154
Revised: 2026/10/06 11:26:59.015397

Settings: home location (for distances and the map) and system integration.
"""

import logging
import os

import flet as ft

from bounty_board.application.ports.geocoding import GeocodeError
from bounty_board.application.services import AppServices
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.settings.fields import saver, section, switch_setting

logger = logging.getLogger("bounty_board.ui.views.settings.place_system")


def home_section(page: ft.Page, services: AppServices) -> ft.Container:
    home = services.settings.current.home
    field = ft.TextField(
        label="Home (city, country)", value=home.label, dense=True, width=320, hint_text="e.g. Vigo, Spain"
    )
    where = ft.Text(_where(services), size=12, color=tk.MUTED)
    set_button = ft.FilledTonalButton("Set", icon=ft.Icons.MY_LOCATION)
    clear_button = ft.TextButton("Clear", icon=ft.Icons.CLEAR, disabled=not home.is_set)

    def locate(_) -> None:
        place = (field.value or "").strip()
        if not place:
            field.error = "Type a place first"
            page.update()
            return
        set_button.disabled = True
        page.update()
        try:
            found = services.geocoding.set_home(place)
        except GeocodeError as ex:
            field.error = f"Location service unavailable: {ex}"
        else:
            field.error = None if found else "Place not found; try “City, Country”"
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
        "Home location",
        ft.Row([field, set_button, clear_button], vertical_alignment=ft.CrossAxisAlignment.START),
        where,
        note=(
            "Used for distance badges, the distance filter, the map and the store event search. Looked up once "
            "via OpenStreetMap, or click the home button on the Map tab to pick the point on the map."
        ),
    )


def system_section(page: ft.Page, services: AppServices) -> ft.Container:
    def toggle_logon(e) -> None:
        try:
            services.start_at_logon.set(bool(e.control.value))
        except OSError as ex:
            logger.error("changing start at logon failed: %s", ex)
            e.control.value = not e.control.value
            tk.show_message(page, f"Could not change start at logon: {ex}", error=True)
            page.update()

    def open_folder(_) -> None:
        try:
            os.startfile(services.data_dir)  # noqa: S606 -- opens Explorer on our own folder
        except OSError as ex:
            tk.show_message(page, f"Could not open the folder: {ex}", error=True)

    return section(
        "System",
        switch_setting(
            "Keep running in the tray when I close the window",
            services.settings.current.close_to_tray,
            saver(services.settings, "close_to_tray"),
        ),
        ft.Switch(
            label="Start at logon (in the tray)",
            value=services.settings.current.start_at_logon,
            on_change=toggle_logon,
        ),
        ft.Row([
            ft.Text(str(services.data_dir), size=12, color=tk.MUTED, selectable=True, expand=True),
            ft.TextButton("Open data folder", icon=ft.Icons.FOLDER_OPEN, on_click=open_folder),
        ]),
        note=(
            "With the tray option off, closing the window quits Bounty Board and alerts stop until you start it "
            "again. With it on, use Quit in the tray menu to exit."
        ),
    )


def _where(services: AppServices) -> str:
    home = services.settings.current.home
    if not home.is_set:
        return "Not set"
    return f"{home.label} ({home.latitude:.4f}, {home.longitude:.4f})"
