#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.889936
Revised: 2026/11/11 17:09:35.568945

Players tab: the people you register for tournaments. Each card opens with a
header (initials, name, and a muted line with username and player ID; then
the TCG+ sign-in from ``player_account`` and a ⋮ menu holding Delete),
followed by two rows of fields: tournament identity, then contact and
personal details; and a row saying where the player gets the alerts about
their own events (email switch and address, Telegram chat ID with a detect
button). Every field is edited in place (saved on Enter or when you
leave it) and has a copy button at its end; the same details appear under a
tournament when you press Register. Countries are picked from a list and the
date of birth from a calendar (or typed). Signing a player in to their own
TCG+ account lets the Stores tab and the map register them for store events.
"""

import datetime as dt
import logging
from collections.abc import Callable
from dataclasses import dataclass
from typing import Self

import flet as ft

from bounty_board.application.dispatch import DispatchResult
from bounty_board.application.failures import Source, failure_text
from bounty_board.application.players import InvalidPlayerField
from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.services import AppServices
from bounty_board.domain.phone_countries import PhoneCountry, country_named
from bounty_board.domain.players import Player, player_field_label
from bounty_board.domain.store_entries import TcgPlusAccount
from bounty_board.i18n import t
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui, unexpected_text
from bounty_board.ui.formatting import player_names
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.phone_country import CountryPicker, dial_prefix
from bounty_board.ui.views.player_account import AccountRows
from bounty_board.ui.views.settings.fields import text_setting
from bounty_board.ui.views.telegram_chat import detect_into
from bounty_board.ui.views.test_result import show_test_result

logger = logging.getLogger("bounty_board.ui.views.players")

HINTS = {"birth_date": "players.hint.birth_date", "bandai_id": "players.hint.bandai_id", "phone": "players.hint.phone"}
"""Catalog keys of the hints shown in empty fields."""
FIELD_ROWS = (("first_name", "last_name", "username", "bandai_id"), ("email", "phone", "country", "birth_date"))
"""The card's two rows of fields: who the player is at a tournament (names, then the two handles), then how to
reach them and their personal details. The dialling code has no field: it comes from the phone's country picker."""
FIELD_COLUMNS = {"xs": 12, "sm": 6, "md": 3}
"""Grid width of each field: four per row on a normal window, two on a narrow one, one on a very narrow one."""
CHANNEL_COLUMNS = {"xs": 12, "md": 6}
"""Grid width of each alerts channel (its switch, then its field): email on the left half, Telegram on the right, so
neither moves when the other's field shows or hides; one under the other on a narrow window."""
HEADER_COLUMNS = ({"xs": 12, "md": 5}, {"xs": 12, "md": 7})
"""Grid width of the header's identity and its controls: side by side on a normal window; on a narrow one the
controls drop under the name instead of squeezing it."""
TEST_THREAD = "bounty-board-player-test"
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


def _same_email(a: str, b: str) -> bool:
    return bool(b) and a.strip().casefold() == b.strip().casefold()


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
    def of(cls, player: Player) -> Self:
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


class _AlertsRow:
    """Where a player gets the alerts about their own events: an email switch and the address, a Telegram switch
    and the chat ID (its search button detects it from the last message to the app's bot), then Send test and a
    warning naming a switched-on channel with nowhere to send. Each field shows only while its switch is on. The
    address starts as the player's Email and follows it until another one is typed; typing their Email back makes
    it follow again."""

    def __init__(
        self, page: ft.Page, services: AppServices, player: Player, save: Callable[[str, str], str | None]
    ) -> None:
        self._page = page
        self._s = services
        self._player = player
        """As last saved from this card (the card keeps the player it was built with)."""
        self._save = save
        self._address = text_setting(
            player_field_label("alert_email"),
            player.alert_address,
            self._save_address,
            hint=t("players.hint.alert_email"),
            width=None,
        )
        self._chat = text_setting(
            player_field_label("telegram_chat_id"),
            player.telegram_chat_id,
            lambda text: self._saved(self._save("telegram_chat_id", text)),
            hint=t("players.hint.telegram_chat_id"),
            width=None,
        )
        self._chat.suffix_icon = ft.IconButton(
            ft.Icons.SEARCH,
            tooltip=t("settings.channels.detect"),
            icon_size=18,
            on_click=detect_into(page, self._chat, services.notification_setup.find_telegram_chat),
        )
        self._test = ft.TextButton(t("players.send_test"), icon=ft.Icons.SEND, on_click=self._send_test)
        self._warning = ft.Text(size=12, color=tk.color("danger"))
        self._footer = ft.Container(
            ft.Row([self._test, self._warning], spacing=12, wrap=True, vertical_alignment=ft.CrossAxisAlignment.CENTER),
            col=12,
        )
        halves: list[ft.Control] = []
        self._cells: dict[str, ft.Container] = {}
        for name, field in (("email_alerts", self._address), ("telegram_alerts", self._chat)):
            on = getattr(player, name)
            cell = self._cells[name] = ft.Container(field, expand=True, visible=on)
            switch = ft.Switch(
                label=t(f"players.{name}"),
                value=on,
                on_change=lambda e, name=name: self._toggle(name, bool(e.control.value)),
            )
            row = ft.Row([switch, cell], spacing=12, vertical_alignment=ft.CrossAxisAlignment.CENTER)
            halves.append(ft.Container(row, col=CHANNEL_COLUMNS))
        self._check()
        self.control = ft.ResponsiveRow(
            [*halves, self._footer], spacing=12, run_spacing=8, vertical_alignment=ft.CrossAxisAlignment.CENTER
        )

    def follow_email(self, saved: Player) -> None:
        """Their Email was saved: an address that follows it shows the new one."""
        self._player = saved
        if not saved.alert_email:
            self._address.value = saved.email
        if saved.email_alerts:  # hidden, the field goes out with its value when its switch shows it
            self._address.update()
        self._check(update=True)

    def _save_address(self, text: str) -> str | None:
        own = self._player.email
        return self._saved(self._save("alert_email", "" if _same_email(text, own) else text))

    def _saved(self, error: str | None) -> str | None:
        """After a field saved (or was turned down): reload the player and say again what's missing."""
        if error is None:
            self._reload()
            self._check(update=True)
        return error

    def _toggle(self, name: str, on: bool) -> None:
        """Save an alerts switch and show or hide its field."""
        self._player = self._s.players.set_switch(self._player.id, name, on)
        self._cells[name].visible = on
        self._cells[name].update()
        self._check(update=True)

    def _check(self, update: bool = False) -> None:
        """Show Send test while a channel is on, and name each switched-on channel with nowhere to send."""
        p = self._player
        missing = [
            t(key)
            for on, address, key in (
                (p.email_alerts, p.alert_address, "players.no_alert_email"),
                (p.telegram_alerts, p.telegram_chat_id, "players.no_chat_id"),
            )
            if on and not address
        ]
        was_shown = self._footer.visible
        self._footer.visible = p.email_alerts or p.telegram_alerts
        self._warning.value = " · ".join(missing)
        self._warning.visible = bool(missing)
        if update and (was_shown or self._footer.visible):  # hidden both times: nothing to redraw
            self._footer.update()

    def _reload(self) -> None:
        self._player = next((p for p in self._s.players.all() if p.id == self._player.id), self._player)

    def _send_test(self, _) -> None:
        """Send the test away from the UI (SMTP and Telegram can take a while); Send test is dimmed meanwhile."""
        self._test.disabled = True
        self._test.update()
        player_id = self._player.id

        def work() -> tuple[DispatchResult, dict[int, str]]:
            return self._s.notification_setup.send_player_test(player_id), player_names(self._s.players.all())

        def done(outcome: tuple[DispatchResult, dict[int, str]] | None, error: Exception | None) -> None:
            self._test.disabled = False
            if outcome is None:
                tk.show_message(self._page, unexpected_text(error), error=True)
            else:
                result, names = outcome
                show_test_result(self._page, result, t("players.test_nowhere"), names)
            self._page.update()

        run_off_ui(self._page, TEST_THREAD, work, done)


class PlayersView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._confirm_delete: int | None = None
        self._cards = CardCache()
        self._accounts = AccountRows(page, services, self._rerender)
        self._vault_notice = tk.FailureNotice(page)
        self._email_followers: dict[int, Callable[[Player], None]] = {}
        """Per player, what their card's Alert email does when their Email is saved."""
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
            logger.error("TCG+ sessions unreadable: %s", ex)
            self._vault_notice.failed(failure_text(ex, Source.TCG_PLUS))
            accounts = {}
        else:
            self._vault_notice.succeeded()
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
        rows.append(self._alerts_row(player, identity))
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
        if name == "email" and player.id in self._email_followers:
            self._email_followers[player.id](saved)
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

    def _alerts_row(self, player: Player, identity: _Identity) -> ft.ResponsiveRow:
        row = _AlertsRow(self._page, self._s, player, lambda name, text: self._save(player, name, text, identity))
        self._email_followers[player.id] = row.follow_email
        return row.control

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
            today = self._s.board.today()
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
            logger.error("player %d's TCG+ session not forgotten, player kept: %s", player_id, ex)
            tk.show_message(self._page, t("settings.secret.save_failed"), error=True)
            return
        self._s.players.delete(player_id)
        self._confirm_delete = None
        self._rerender()

    def _rerender(self) -> None:
        self.refresh()
        self._page.update()
