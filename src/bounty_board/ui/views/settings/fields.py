#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.688245
Revised: 2026/11/15 02:47:40.454771

Inline-editing building blocks for the Settings tab: text fields that save on
Enter or when focus leaves, switches that save on toggle. A rejected value
shows its error under the field and is not saved.
"""

import logging
from collections.abc import Callable

import flet as ft

from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.domain.preferences import Settings
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import parse_bounded_int

logger = logging.getLogger("bounty_board.ui.views.settings.fields")

type Saver = Callable[[str], str | None]
"""Persists a value; returns an error message, or ``None`` on success."""


def saver(settings: SettingsRepository, path: str) -> Callable[[object], None]:
    """Setter for a dotted settings attribute, e.g. ``saver(repo, "email.smtp_host")``.

    A failed write raises ``tk.SaveFailed`` (logged, with its words); the field or switch that called it shows it.
    """
    *parents, name = path.split(".")

    def save(value: object) -> None:
        def change(s: Settings) -> None:
            target = s
            for parent in parents:
                target = getattr(target, parent)
            setattr(target, name, value)

        tk.update_settings(settings, change)

    return save


def save_from_event[T](save: Callable[[T], None], value: T, e, restore: Callable[[], None] | None = None) -> None:
    """Run a ``saver`` from a control's event; when the write fails say so and call ``restore`` (put the
    control back to the saved value)."""
    try:
        save(value)
    except tk.SaveFailed as ex:
        if restore is not None:
            restore()
        page = e.control.page
        if page is not None:
            tk.show_message(page, ex.text, error=True)


def text_setting(
    label: str,
    value: str,
    save: Saver,
    *,
    hint: str | None = None,
    password: bool = False,
    width: int | None = 320,
) -> ft.TextField:
    field, _commit = saving_text_setting(label, value, save, hint=hint, password=password, width=width)
    return field


def saving_text_setting(
    label: str,
    value: str,
    save: Saver,
    *,
    hint: str | None = None,
    password: bool = False,
    width: int | None = 320,
) -> tuple[ft.TextField, Callable[[], None]]:
    """The text field of ``text_setting``, and the function that saves its current text the way a submit or a blur
    does, for a value put into the field from code (a Detect's result, a picked country)."""
    field = ft.TextField(
        label=label,
        value=value,
        hint_text=hint,
        password=password,
        can_reveal_password=password,
        dense=True,
        width=width,
    )
    state = {"saved": value}

    def commit(_) -> None:
        current = field.value or ""
        if current == state["saved"]:
            if field.error is not None:  # a rejected edit put back to the saved value: nothing is wrong any more
                field.error = None
                field.update()
            return
        try:
            error = save(current)
        except tk.SaveFailed as ex:
            error = ex.text
        field.error = error
        if error is None:
            state["saved"] = current
            field.helper = t("settings.saved")
        field.update()

    field.on_blur = commit
    field.on_submit = commit
    return field, lambda: commit(None)


def int_setting(
    label: str, value: int, low: int, high: int, save: Callable[[int], None], suffix: str = ""
) -> ft.TextField:
    def parse_and_save(text: str) -> str | None:
        number = parse_bounded_int(text, low, high)
        if number is None:
            return t("settings.whole_number", low=low, high=high)
        save(number)
        return None

    field = text_setting(label, str(value), parse_and_save, width=200)
    field.suffix = suffix or None
    field.keyboard_type = ft.KeyboardType.NUMBER
    return field


def switch_setting(label: str, value: bool, save: Callable[[bool], None]) -> ft.Switch:
    """A switch that saves on toggle; when the save fails it flips back and says why."""

    def toggled(e) -> None:
        switch = e.control

        def restore() -> None:
            switch.value = not switch.value
            switch.update()

        save_from_event(save, bool(switch.value), e, restore)

    return ft.Switch(label=label, value=value, on_change=toggled)


SWITCH_COLUMNS: ft.ResponsiveNumber = {"xs": 12, "md": 6, "xl": 4}
"""Grid width of each switch in ``switch_grid``: one column on a narrow window, two on a medium one, three wide."""


def switch_grid(switches: list[ft.Switch]) -> ft.ResponsiveRow:
    """Switches laid out in as many columns as the window has room for, filled left to right."""
    cells: list[ft.Control] = [ft.Container(s, col=SWITCH_COLUMNS) for s in switches]
    return ft.ResponsiveRow(cells, spacing=12, run_spacing=4)


def section(title: str, *controls: ft.Control, note: str | None = None) -> ft.Container:
    body: list[ft.Control] = [tk.section_title(title)]
    if note:
        body.append(ft.Text(note, size=12, color=tk.MUTED))
    body += controls
    return ft.Container(
        content=ft.Column(body, spacing=10),
        bgcolor=ft.Colors.SURFACE_CONTAINER_LOW,
        border=ft.Border.all(1, ft.Colors.OUTLINE_VARIANT),
        border_radius=12,
        padding=16,
    )
