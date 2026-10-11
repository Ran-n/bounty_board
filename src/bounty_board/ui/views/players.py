#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.889936
Revised: 2026/10/11 15:48:21.836239

Players tab: the people you register for tournaments. Each card opens with a
header (initials, name, and a muted line with username and player ID; then
the TCG+ sign-in from ``player_account`` and a ⋮ menu holding Delete),
followed by two rows of fields: tournament identity, then contact and
personal details. Every field is edited in place (saved on Enter or when you
leave it) and has a copy button at its end; the same details appear under a
tournament when you press Register. Countries are picked from a list and the
date of birth from a calendar (or typed). Signing a player in to their own
TCG+ account lets the Stores tab and the map register them for store events.
"""

import datetime as dt
from dataclasses import dataclass

import flet as ft

from bounty_board.application.players import InvalidPlayerField
from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.services import AppServices
from bounty_board.domain.phone_countries import PhoneCountry, country_named
from bounty_board.domain.players import Player, player_field_label
from bounty_board.domain.store_entries import TcgPlusAccount
from bounty_board.i18n import t
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.phone_country import CountryPicker, dial_prefix
from bounty_board.ui.views.player_account import AccountRows
from bounty_board.ui.views.settings.fields import text_setting

HINTS = {"birth_date": "players.hint.birth_date", "bandai_id": "players.hint.bandai_id", "phone": "players.hint.phone"}
"""Catalog keys of the hints shown in empty fields."""
FIELD_ROWS = (("first_name", "last_name", "username", "bandai_id"), ("email", "phone", "country", "birth_date"))
"""The card's two rows of fields: who the player is at a tournament (names, then the two handles), then how to
reach them and their personal details. The dialling code has no field: it comes from the phone's country picker."""
FIELD_COLUMNS = {"xs": 12, "sm": 6, "md": 3}
"""Grid width of each field: four per row on a normal window, two on a narrow one, one on a very narrow one."""
HEADER_COLUMNS = ({"xs": 12, "md": 5}, {"xs": 12, "md": 7})
"""Grid width of the header's identity and its controls: side by side on a normal window; on a narrow one the
controls drop under the name instead of squeezing it."""
AVATAR_RADIUS = 18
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


def _first_letter(text: str) -> str:
    return next((c for c in text if c.isalpha()), "")


def initials(player: Player) -> str:
    """The first letters of the player's first and last names, else of their username; ``""`` when there are none."""
    names = _first_letter(player.first_name) + _first_letter(player.last_name)
    return (names or _first_letter(player.username)).upper()


def identity_line(player: Player) -> str:
    """The muted line under the name: username and player ID, whichever are filled."""
    parts = [player.username, t("players.player_id_short", id=player.bandai_id) if player.bandai_id else ""]
    return " · ".join(p for p in parts if p)


@dataclass(frozen=True, slots=True)
class _Identity:
    """The header's avatar, name and subline, kept so a saved field can refresh them in place."""

    avatar: ft.CircleAvatar
    title: ft.Text
    subline: ft.Text

    @classmethod
    def of(cls, player: Player) -> _Identity:
        identity = cls(
            ft.CircleAvatar(
                radius=AVATAR_RADIUS, bgcolor=ft.Colors.PRIMARY_CONTAINER, color=ft.Colors.ON_PRIMARY_CONTAINER
            ),
            ft.Text(size=16, weight=ft.FontWeight.W_600),
            ft.Text(size=12, color=tk.MUTED),
        )
        identity.show(player)
        return identity

    def show(self, player: Player) -> None:
        letters = initials(player)
        self.avatar.content = (
            ft.Text(letters, weight=ft.FontWeight.W_600)
            if letters
            else ft.Icon(ft.Icons.PERSON, color=ft.Colors.ON_PRIMARY_CONTAINER)
        )
        self.title.value = player.display_name
        self.subline.value = identity_line(player)
        self.subline.visible = bool(self.subline.value)

    @property
    def control(self) -> ft.Control:
        return ft.Row(
            [self.avatar, ft.Column([self.title, self.subline], spacing=0, tight=True, expand=True)],
            spacing=12,
            vertical_alignment=ft.CrossAxisAlignment.CENTER,
        )


class PlayersView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._confirm_delete: int | None = None
        self._cards = CardCache()
        self._accounts = AccountRows(page, services, self._rerender)
        self._list = ft.ListView(expand=True, spacing=10, padding=ft.Padding.only(right=12, bottom=20))
        add = ft.FilledTonalButton(t("players.add"), icon=ft.Icons.PERSON_ADD_ALT_1, on_click=lambda _: self._add())
        note = ft.Text(
            t("players.note"),
            size=12,
            color=tk.MUTED,
        )
        self.control = ft.Column([ft.Row([add, note], spacing=12, wrap=True), self._list], expand=True, spacing=10)

    def refresh(self) -> None:
        players = self._s.players.all()
        theme = themes.active()
        try:
            accounts = self._s.entries.accounts()
        except SecretVaultError as ex:
            tk.show_message(self._page, t("settings.secret.unavailable", error=ex), error=True)
            accounts = {}
        self._list.controls = [
            self._cards.get(
                (p, self._confirm_delete == p.id, theme, self._accounts.key(p, accounts.get(p.id))),
                lambda p=p: self._card(p, accounts.get(p.id)),
            )
            for p in players
        ] or [tk.empty_state(t("players.empty"), ft.Icons.GROUP_OUTLINED)]
        self._cards.done()

    def _card(self, player: Player, account: TcgPlusAccount | None) -> ft.Container:
        identity = _Identity.of(player)
        rows: list[ft.Control] = [self._header(player, account, identity)]
        token = self._accounts.token_row(player, account)
        if token is not None:
            rows.append(token)
        rows += [
            ft.ResponsiveRow(
                [ft.Container(self._field(player, name, identity), col=FIELD_COLUMNS) for name in names],
                spacing=12,
                run_spacing=8,
            )
            for names in FIELD_ROWS
        ]
        return ft.Container(
            content=ft.Column(rows, spacing=12),
            bgcolor=ft.Colors.SURFACE_CONTAINER_LOW,
            border=ft.Border.all(1, ft.Colors.OUTLINE_VARIANT),
            border_radius=12,
            padding=16,
        )

    def _header(self, player: Player, account: TcgPlusAccount | None, identity: _Identity) -> ft.ResponsiveRow:
        confirming = self._confirm_delete == player.id
        account_controls = [] if confirming else self._accounts.header_controls(player, account)
        actions = ft.Row(
            # while asking whether to delete, the question stands alone so it fits on one line
            [*account_controls, *self._delete_controls(player)],
            spacing=8,
            wrap=True,
            alignment=ft.MainAxisAlignment.END,
            vertical_alignment=ft.CrossAxisAlignment.CENTER,
        )
        identity_col, actions_col = HEADER_COLUMNS
        return ft.ResponsiveRow(
            [ft.Container(identity.control, col=identity_col), ft.Container(actions, col=actions_col)],
            spacing=12,
            run_spacing=8,
            vertical_alignment=ft.CrossAxisAlignment.CENTER,
        )

    def _save(self, player: Player, name: str, text: str, identity: _Identity) -> str | None:
        try:
            saved = self._s.players.set_field(player.id, name, text)
        except InvalidPlayerField as ex:
            return str(ex)
        identity.show(saved)
        return None

    def _field(self, player: Player, name: str, identity: _Identity) -> ft.TextField:
        label = player_field_label(name)
        field = text_setting(
            label,
            getattr(player, name),
            lambda text: self._save(player, name, text, identity),
            hint=t(HINTS[name]) if name in HINTS else None,
            width=None,
        )
        field.suffix_icon = self._copy_button(field, label)
        if name == "phone":
            self._add_phone_country(player, field, identity)
        elif name == "country":
            self._add_country(player, field)
        elif name == "birth_date":
            self._add_calendar(field)
        return field

    def _add_phone_country(self, player: Player, phone: ft.TextField, identity: _Identity) -> None:
        """Put the country picker inside the phone field, in front of the dialling code."""

        def pick(country: PhoneCountry) -> None:
            phone.error = self._save(player, "phone_country", country.code, identity)
            if phone.error is None:
                phone.prefix = dial_prefix(country.code)
            phone.update()

        phone.prefix = dial_prefix(player.phone_country)
        phone.prefix_icon = CountryPicker(player.phone_country, pick, tooltip=t("players.phone_country")).control

    def _add_country(self, player: Player, field: ft.TextField) -> None:
        """Country is picked from the flag menu inside the field, never typed, so it always matches the list."""

        def pick(country: PhoneCountry) -> None:
            field.value = country.name
            field.on_submit(None)

        known = country_named(player.country)
        field.read_only = True
        field.hint_text = t("players.pick_from_list")
        field.prefix_icon = CountryPicker(
            known.code if known else "", pick, tooltip=t("players.pick_country"), dial_codes=False
        ).control

    def _add_calendar(self, field: ft.TextField) -> None:
        """A calendar button at the end of the date of birth field, before its copy button; typing still works."""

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
                    help_text=t("player.field.birth_date"),
                    on_change=pick,
                )
            )

        calendar = ft.IconButton(
            ft.Icons.CALENDAR_MONTH, tooltip=t("players.pick_date"), icon_size=18, on_click=open_calendar
        )
        field.suffix_icon = ft.Row([calendar, field.suffix_icon], spacing=0, tight=True)

    def _copy_button(self, field: ft.TextField, label: str) -> ft.IconButton:
        def copy(_) -> None:
            value = (field.value or "").strip()
            if value:
                tk.copy_to_clipboard(self._page, value, label)
            else:
                tk.show_message(self._page, t("players.empty_field", field=label), error=True)

        return ft.IconButton(
            ft.Icons.CONTENT_COPY,
            tooltip=t("common.copy_what", what=label, what_lower=label.lower()),
            icon_size=16,
            icon_color=tk.MUTED,
            on_click=copy,
        )

    def _delete_controls(self, player: Player) -> list[ft.Control]:
        if self._confirm_delete != player.id:
            return [
                ft.PopupMenuButton(
                    icon=ft.Icons.MORE_VERT,
                    icon_color=tk.MUTED,
                    tooltip=t("players.more_actions"),
                    items=[
                        ft.PopupMenuItem(
                            t("players.delete_menu"),
                            icon=ft.Icons.DELETE_OUTLINE,
                            on_click=lambda _: self._ask(player.id),
                        )
                    ],
                )
            ]
        return [
            ft.Text(t("players.confirm_delete", name=player.display_name), size=13),
            ft.FilledTonalButton(t("common.delete"), icon=ft.Icons.DELETE, on_click=lambda _: self._delete(player.id)),
            ft.TextButton(t("players.keep"), on_click=lambda _: self._ask(None)),
        ]

    def _add(self) -> None:
        self._s.players.add()
        self._rerender()

    def _ask(self, player_id: int | None) -> None:
        self._confirm_delete = player_id
        self._rerender()

    def _delete(self, player_id: int) -> None:
        try:
            self._s.entries.sign_out(player_id)  # its TCG+ session must not outlive it
        except SecretVaultError as ex:
            tk.show_message(self._page, t("settings.secret.save_failed", error=ex), error=True)
            return
        self._s.players.delete(player_id)
        self._confirm_delete = None
        self._rerender()

    def _rerender(self) -> None:
        self.refresh()
        self._page.update()
