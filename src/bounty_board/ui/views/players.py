#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.889936
Revised: 2026/10/05 15:19:32.472445

Players tab: the people you register for tournaments. Every field is edited
in place (saved on Enter or when you leave it) and has a copy button; the
same details appear under a tournament when you press Register. Countries
are picked from a list and the date of birth from a calendar (or typed).
"""

import datetime as dt

import flet as ft

from bounty_board.application.players import InvalidPlayerField
from bounty_board.application.services import AppServices
from bounty_board.domain.phone_countries import PhoneCountry, country_named
from bounty_board.domain.players import PLAYER_FIELDS, Player
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.phone_country import CountryPicker, dial_prefix
from bounty_board.ui.views.settings.fields import text_setting

HINTS = {"birth_date": "YYYY-MM-DD", "bandai_id": "digits only", "phone": "600 000 000"}
EDITED_FIELDS = [(name, label) for name, label in PLAYER_FIELDS if name != "phone_country_code"]
"""The dialling code is not typed: it comes from the country picked inside the phone field."""
OLDEST_BIRTH_DATE = dt.date(1900, 1, 1)


def picked_day(value: dt.date | None) -> dt.date | None:
    """The calendar day a DatePicker returned.

    Flet can send the picked local midnight back as a UTC datetime, which
    falls on the previous day east of Greenwich; converting it back to local
    time recovers the day that was clicked.
    """
    if isinstance(value, dt.datetime):
        return (value.astimezone() if value.tzinfo else value).date()
    return value


class PlayersView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._confirm_delete: int | None = None
        self._list = ft.ListView(expand=True, spacing=10, padding=ft.Padding.only(right=12, bottom=20))
        add = ft.FilledTonalButton("Add player", icon=ft.Icons.PERSON_ADD_ALT_1, on_click=lambda _: self._add())
        note = ft.Text(
            "Saved on this PC only. Press Register on a tournament to copy these details into its form.",
            size=12,
            color=tk.MUTED,
        )
        self.control = ft.Column([ft.Row([add, note], spacing=12, wrap=True), self._list], expand=True, spacing=10)

    def refresh(self) -> None:
        players = self._s.players.all()
        self._list.controls = [self._card(p) for p in players] or [
            tk.empty_state("No players yet. Add yourself and anyone you register for.", ft.Icons.GROUP_OUTLINED)
        ]

    def _card(self, player: Player) -> ft.Container:
        title = ft.Text(player.display_name, size=16, weight=ft.FontWeight.W_600, expand=True)
        fields = [self._field(player, name, label, title) for name, label in EDITED_FIELDS]
        return ft.Container(
            content=ft.Column(
                [ft.Row([title, *self._delete_controls(player)]), ft.Row(fields, wrap=True, spacing=12, run_spacing=8)],
                spacing=8,
            ),
            bgcolor=ft.Colors.SURFACE_CONTAINER_LOW,
            border=ft.Border.all(1, ft.Colors.OUTLINE_VARIANT),
            border_radius=12,
            padding=14,
        )

    def _save(self, player: Player, name: str, text: str, title: ft.Text) -> str | None:
        try:
            saved = self._s.players.set_field(player.id, name, text)
        except InvalidPlayerField as ex:
            return str(ex)
        title.value = saved.display_name
        return None

    def _field(self, player: Player, name: str, label: str, title: ft.Text) -> ft.Row:
        field = text_setting(
            label,
            getattr(player, name),
            lambda text: self._save(player, name, text, title),
            hint=HINTS.get(name),
            width=240,
        )
        copy_button = self._copy_button(field, label)
        if name == "phone":
            self._add_phone_country(player, field, title)
        elif name == "country":
            self._add_country(player, field)
        elif name == "birth_date":
            self._add_calendar(field)
        return ft.Row([field, copy_button], spacing=0, tight=True)

    def _add_phone_country(self, player: Player, phone: ft.TextField, title: ft.Text) -> None:
        """Put the country picker inside the phone field, in front of the dialling code."""

        def pick(country: PhoneCountry) -> None:
            phone.error = self._save(player, "phone_country", country.code, title)
            if phone.error is None:
                phone.prefix = dial_prefix(country.code)
            phone.update()

        phone.prefix = dial_prefix(player.phone_country)
        phone.prefix_icon = CountryPicker(player.phone_country, pick, tooltip="Phone's country").control

    def _add_country(self, player: Player, field: ft.TextField) -> None:
        """Country is picked from the flag menu inside the field, never typed, so it always matches the list."""

        def pick(country: PhoneCountry) -> None:
            field.value = country.name
            field.on_submit(None)

        known = country_named(player.country)
        field.read_only = True
        field.hint_text = "Pick from the list"
        field.prefix_icon = CountryPicker(
            known.code if known else "", pick, tooltip="Pick the country", dial_codes=False
        ).control

    def _add_calendar(self, field: ft.TextField) -> None:
        """A calendar button at the end of the date of birth field; the date can still be typed."""

        def pick(e: ft.Event[ft.DatePicker]) -> None:
            day = picked_day(e.control.value)
            if day is not None:
                field.value = day.isoformat()
                field.on_submit(None)

        def open_calendar(_) -> None:
            today = dt.date.today()
            try:
                current: dt.date | None = dt.date.fromisoformat((field.value or "").strip())
            except ValueError:
                current = None
            if current is not None and not OLDEST_BIRTH_DATE <= current <= today:
                current = None
            self._page.show_dialog(
                ft.DatePicker(
                    value=current,
                    first_date=OLDEST_BIRTH_DATE,
                    last_date=today,
                    current_date=today,
                    entry_mode=ft.DatePickerEntryMode.CALENDAR,
                    # A birth date is usually decades back: start on the years, not this month.
                    date_picker_mode=ft.DatePickerMode.DAY if current else ft.DatePickerMode.YEAR,
                    help_text="Date of birth",
                    on_change=pick,
                )
            )

        field.suffix_icon = ft.IconButton(
            ft.Icons.CALENDAR_MONTH, tooltip="Pick from a calendar", icon_size=18, on_click=open_calendar
        )

    def _copy_button(self, field: ft.TextField, label: str) -> ft.IconButton:
        def copy(_) -> None:
            value = (field.value or "").strip()
            if value:
                tk.copy_to_clipboard(self._page, value, label)
            else:
                tk.show_message(self._page, f"{label} is empty", error=True)

        return ft.IconButton(ft.Icons.CONTENT_COPY, tooltip=f"Copy {label.lower()}", icon_size=18, on_click=copy)

    def _delete_controls(self, player: Player) -> list[ft.Control]:
        if self._confirm_delete != player.id:
            return [ft.TextButton("Delete", icon=ft.Icons.DELETE_OUTLINE, on_click=lambda _: self._ask(player.id))]
        return [
            ft.Text(f"Delete {player.display_name}?", size=13),
            ft.FilledTonalButton("Delete", icon=ft.Icons.DELETE, on_click=lambda _: self._delete(player.id)),
            ft.TextButton("Keep", on_click=lambda _: self._ask(None)),
        ]

    def _add(self) -> None:
        self._s.players.add()
        self._rerender()

    def _ask(self, player_id: int | None) -> None:
        self._confirm_delete = player_id
        self._rerender()

    def _delete(self, player_id: int) -> None:
        self._s.players.delete(player_id)
        self._confirm_delete = None
        self._rerender()

    def _rerender(self) -> None:
        self.refresh()
        self._page.update()
