#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.842154
Revised: 2026/11/15 02:47:41.665198

Settings: home location (for distances and the map; typed, or picked on the
Map tab) and system integration: tray, start at logon, browser, the data
folder, the Detailed log switch, the logs folder and Save diagnostics (one
zip to attach to a problem report).
"""

import datetime as dt
import logging
import os
from collections.abc import Callable
from pathlib import Path

import flet as ft

from bounty_board.application.failures import os_failure_text
from bounty_board.application.ports.geocoding import GeocodeError
from bounty_board.application.services import AppServices
from bounty_board.i18n import decimal, t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui, unexpected_text
from bounty_board.ui.views.settings.fields import saver, section, switch_setting

logger = logging.getLogger("bounty_board.ui.views.settings.place_system")

GEOCODE_THREAD = "bounty-board-geocode-home"
DIAGNOSTICS_THREAD = "bounty-board-diagnostics"
LOGON_THREAD = "bounty-board-start-at-logon"
DEFAULT_KEY = "default"
"""The browser list's option for the Windows default browser (saved as an empty string)."""


def home_section(page: ft.Page, services: AppServices, pick_on_map: Callable[[], None] | None = None) -> ft.Container:
    """Home by place name (Set, Clear), or by clicking the map when ``pick_on_map`` opens it in picking mode."""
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
        set_button.disabled = True  # dimmed while the geocoder answers, on a thread of its own
        page.update()

        def done(found: object, error: Exception | None) -> None:
            set_button.disabled = False
            if isinstance(error, GeocodeError):
                field.error = t("settings.home.unavailable")
            elif error is not None:
                field.error = unexpected_text(error)
            else:
                field.error = None if found else t("settings.home.not_found")
                if found and services.settings.current.stores.enabled:
                    services.scheduler.trigger_stores_check()  # search store events around the new home now
            where.value = _where(services)
            clear_button.disabled = not services.settings.current.home.is_set
            page.update()

        run_off_ui(page, GEOCODE_THREAD, lambda: services.geocoding.set_home(place), done, expected=(GeocodeError,))

    def clear(_) -> None:
        try:
            services.geocoding.clear_home()
        except OSError as ex:
            logger.error("clearing home failed: %s", ex)
            tk.show_message(page, t("settings.save_error", error=os_failure_text(ex)), error=True)
            return
        field.value, field.error = "", None
        where.value = _where(services)
        clear_button.disabled = True
        page.update()

    set_button.on_click = locate
    field.on_submit = locate
    clear_button.on_click = clear
    buttons: list[ft.Control] = [field, set_button, clear_button]
    if pick_on_map is not None:
        buttons.append(
            ft.TextButton(
                t("settings.home.pick_on_map"),
                icon=ft.Icons.ADD_LOCATION_ALT_OUTLINED,
                on_click=lambda _: pick_on_map(),
            )
        )
    return section(
        t("settings.home.title"),
        ft.Row(buttons, vertical_alignment=ft.CrossAxisAlignment.START),
        where,
        note=t("settings.home.note"),
    )


def system_section(page: ft.Page, services: AppServices) -> ft.Container:
    def toggle_logon(e) -> None:
        """Write the logon entry (the registry) on a worker; the switch is dimmed meanwhile and put back if it fails."""
        wanted = bool(e.control.value)
        e.control.disabled = True
        page.update()
        run_off_ui(
            page,
            LOGON_THREAD,
            lambda: services.start_at_logon.set(wanted),
            lambda _, error: logon_done(e.control, wanted, error),
            expected=(OSError,),
        )

    def logon_done(control: ft.Switch, wanted: bool, error: Exception | None) -> None:
        control.disabled = False
        if error is not None:
            logger.error("changing start at logon failed: %s", error)
            control.value = not wanted
            text = (
                t("settings.system.logon_failed", error=os_failure_text(error))
                if isinstance(error, OSError)
                else unexpected_text(error)
            )
            tk.show_message(page, text, error=True)
        page.update()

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
            ft.TextButton(
                t("settings.system.open_folder"),
                icon=ft.Icons.FOLDER_OPEN,
                on_click=lambda _: _open_in_explorer(page, services.data_dir),
            ),
        ]),
        *_log_controls(page, services),
        note=t("settings.system.note"),
    )


def _log_controls(page: ft.Page, services: AppServices) -> list[ft.Control]:
    """The Detailed log switch (greyed when ``LOG_LEVEL`` decides), then Open logs folder and Save diagnostics."""
    detailed = switch_setting(
        t("settings.system.debug_log"), services.settings.current.debug_log, saver(services.settings, "debug_log")
    )
    controls: list[ft.Control] = [detailed]
    if services.log_level_env is not None:
        detailed.disabled = True
        controls.append(
            ft.Text(t("settings.system.debug_log_env", value=services.log_level_env), size=12, color=tk.MUTED)
        )
    diagnostics = ft.TextButton(t("settings.system.save_diagnostics"), icon=ft.Icons.SUMMARIZE)
    diagnostics.on_click = lambda _: page.run_task(pick_diagnostics_target, page, services, diagnostics)
    controls.append(
        ft.Row(
            [
                ft.TextButton(
                    t("settings.system.open_logs"),
                    icon=ft.Icons.DESCRIPTION,
                    on_click=lambda _: _open_in_explorer(page, services.log_dir),
                ),
                diagnostics,
            ],
            spacing=6,
            wrap=True,
        )
    )
    return controls


def _open_in_explorer(page: ft.Page, folder: Path) -> None:
    try:
        os.startfile(folder)  # noqa: S606 -- opens Explorer on our own folder
    except OSError as ex:
        logger.error("opening %s in Explorer failed: %s", folder, ex)
        tk.show_message(page, t("settings.system.folder_failed", error=os_failure_text(ex)), error=True)


async def pick_diagnostics_target(page: ft.Page, services: AppServices, button: ft.TextButton | None = None) -> None:
    """Ask where to save the diagnostics zip; a cancelled dialog does nothing."""
    path = await ft.FilePicker().save_file(
        dialog_title=t("settings.system.diagnostics_dialog"),
        file_name=f"bounty_board-diagnostics-{dt.datetime.now().strftime('%Y-%m-%d_%H%M')}.zip",
        file_type=ft.FilePickerFileType.CUSTOM,
        allowed_extensions=["zip"],
    )
    if path:
        save_diagnostics(page, services, Path(path).with_suffix(".zip"), button)


def save_diagnostics(page: ft.Page, services: AppServices, target: Path, button: ft.TextButton | None = None) -> None:
    """Build the zip on a thread of its own (it reads the database and the logs), the button dimmed meanwhile."""
    if button is not None:
        button.disabled = True
        page.update()

    def done(_: object, error: Exception | None) -> None:
        if button is not None:
            button.disabled = False
            page.update()
        if isinstance(error, OSError):
            logger.error("saving the diagnostics to %s failed", target, exc_info=error)
            tk.show_message(page, t("settings.system.diagnostics_failed", error=os_failure_text(error)), error=True)
        elif error is not None:
            tk.show_message(page, unexpected_text(error), error=True)
        else:
            tk.show_message(page, t("settings.system.diagnostics_saved", path=target))

    run_off_ui(page, DIAGNOSTICS_THREAD, lambda: services.diagnostics.build(target), done, expected=(OSError,))


def browser_picker(page: ft.Page, services: AppServices) -> list[ft.Control]:
    """Which browser opens links: the Windows default first, then the installed ones; a note if the pick is gone."""
    browsers = services.browsers
    installed = browsers.installed()
    saved = services.settings.current.browser
    options = [ft.DropdownOption(key=DEFAULT_KEY, text=t("settings.system.browser_default"))]
    options += [ft.DropdownOption(key=b.key, text=b.name) for b in installed]
    missing = ft.Text(t("settings.system.browser_missing"), size=12, color=tk.MUTED, visible=browsers.missing())

    def saved_key() -> str:
        current = services.settings.current.browser
        return current if any(b.key == current for b in installed) else DEFAULT_KEY

    def pick(e) -> None:
        try:
            browsers.choose("" if e.control.value == DEFAULT_KEY else e.control.value)
        except OSError as ex:
            logger.error("choosing the browser failed: %s", ex)
            e.control.value = saved_key()
            tk.show_message(page, t("settings.save_error", error=os_failure_text(ex)), error=True)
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
    point = home.point
    if point is None:
        return t("settings.home.not_set")
    return f"{home.label} ({decimal(point[0], 4)}; {decimal(point[1], 4)})"
