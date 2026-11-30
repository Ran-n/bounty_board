#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.889936
Revised: 2026/11/21 19:17:21.977802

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

import logging
from collections.abc import Callable
from dataclasses import dataclass, field
from typing import Self

import flet as ft

from bounty_board.application.failures import Source, failure_text
from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.services import AppServices
from bounty_board.domain.auto_entry_rules import AutoEntryRule
from bounty_board.domain.phone_countries import PhoneCountry, country_named
from bounty_board.domain.players import Player, field_error, player_field_label
from bounty_board.domain.store_entries import TcgPlusAccount
from bounty_board.i18n import t
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui, unexpected_text
from bounty_board.ui.loader import ViewLoader
from bounty_board.ui.views.auto_entry_rules import RuleEditor
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.phone_country import CountryPicker, dial_prefix
from bounty_board.ui.views.player_account import AccountRows
from bounty_board.ui.views.player_alerts_row import AlertsRow
from bounty_board.ui.views.settings.fields import saving_text_setting

logger = logging.getLogger("bounty_board.ui.views.players")

HINTS = {"birth_date": "players.hint.birth_date", "bandai_id": "players.hint.bandai_id", "phone": "players.hint.phone"}
"""Catalog keys of the hints shown in empty fields."""
FIELD_ROWS = (("first_name", "last_name", "username", "bandai_id"), ("email", "phone", "country", "birth_date"))
"""The card's two rows of fields: who the player is at a tournament (names, then the two handles), then how to
reach them and their personal details. The dialling code has no field: it comes from the phone's country picker."""
FIELD_COLUMNS: ft.ResponsiveNumber = {"xs": 12, "sm": 6, "md": 3}
"""Grid width of each field: four per row on a normal window, two on a narrow one, one on a very narrow one."""
HEADER_COLUMNS: tuple[ft.ResponsiveNumber, ft.ResponsiveNumber] = ({"xs": 12, "md": 5}, {"xs": 12, "md": 7})
"""Grid width of the header's identity and its controls: side by side on a normal window; on a narrow one the
controls drop under the name instead of squeezing it."""
SAVE_THREAD = "bounty-board-player-save"
ADD_THREAD = "bounty-board-player-add"
DELETE_THREAD = "bounty-board-player-delete"
"""Thread names of the Players tab's writes: each runs on a worker and hands its outcome back to the loop."""


@dataclass(frozen=True)
class _Players:
    """The saved players, and who is signed in to TCG+ (``vault_error`` when the sessions could not be read)."""

    players: list[Player]
    accounts: dict[int, TcgPlusAccount]
    vault_error: SecretVaultError | None
    rules: dict[int, list[AutoEntryRule]] = field(default_factory=dict)
    """Each player's automatic entry rules, in their card's order."""
    stores: dict[int, str] = field(default_factory=dict)
    """Every store the app knows, which a rule can name."""


AVATAR_RADIUS = 18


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


class PlayersView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._confirm_delete: int | None = None
        self._cards: CardCache[ft.Control] = CardCache()
        self._loader = ViewLoader(page, "the players", self._read, self._show)
        self._players: list[Player] = []
        self._accounts_now: dict[int, TcgPlusAccount] = {}
        self._generation = 0
        """Counts the failed saves: each one builds the cards again from what is stored, so no typed value stays."""
        self._accounts = AccountRows(page, services, self._rerender)
        self._rules = RuleEditor(page, services, self.refresh)
        self._rules_now: dict[int, list[AutoEntryRule]] = {}
        self._stores_now: dict[int, str] = {}
        self._vault_notice = tk.FailureNotice(page)
        self._alerts_rows: dict[int, AlertsRow] = {}
        """Per player, the alerts row of the card on screen: its Alert email follows their Email when that is saved,
        and a chat Detect found goes into it (the cards are built again while a sign-in or a Detect is under way)."""
        self._list = ft.ListView(
            expand=True, spacing=10, padding=ft.Padding.only(right=12, bottom=20), controls=[tk.loading_state()]
        )
        self._add_button = ft.FilledTonalButton(t("players.add"), icon=ft.Icons.PERSON_ADD_ALT_1, on_click=self._add)
        add = self._add_button
        note = ft.Text(
            t("players.note"),
            size=12,
            color=tk.MUTED,
        )
        self.control = ft.Column([ft.Row([add, note], spacing=12, wrap=True), self._list], expand=True, spacing=10)

    def refresh(self) -> None:
        """Read the players and who is signed in to TCG+, on a worker; the cards stay until they arrive."""
        self._loader.request(None)

    def _read(self, _: None) -> _Players:
        players = self._s.players.all()
        rules: dict[int, list[AutoEntryRule]] = {}
        for rule in self._s.auto_entry_rules.all():
            rules.setdefault(rule.player_id, []).append(rule)
        stores = self._s.auto_entry_rules.stores()
        try:
            return _Players(players, self._s.entries.accounts(), None, rules, stores)
        except SecretVaultError as ex:  # the sessions can't be read: the players are shown as signed out
            logger.error("TCG+ sessions unreadable: %s", ex)
            return _Players(players, {}, ex, rules, stores)

    def _show(self, data: _Players) -> None:
        self._players, self._accounts_now = data.players, data.accounts
        self._rules_now, self._stores_now = data.rules, data.stores
        self._accounts.know(data.players)
        if data.vault_error is None:
            self._vault_notice.succeeded()
        else:
            self._vault_notice.failed(failure_text(data.vault_error, Source.TCG_PLUS))
        self._render()
        self._page.update()

    def _render(self) -> None:
        if not self._loader.loaded:  # the loading state stays until the first read is shown
            return
        theme, accounts = themes.active(), self._accounts_now

        def account_of(p: Player) -> TcgPlusAccount | None:
            return accounts.get(p.stored_id)

        self._list.controls = [
            self._cards.get(
                (
                    p,
                    self._confirm_delete == p.id,
                    theme,
                    self._accounts.key(p, account_of(p)),
                    self._rules.key(self._rules_now.get(p.stored_id, [])),
                    self._generation,
                ),
                lambda p=p: self._card(p, account_of(p)),
            )
            for p in self._players
        ] or [tk.empty_state(t("players.empty"), ft.Icons.GROUP_OUTLINED)]
        listed = {p.id for p in self._players}
        self._alerts_rows = {pid: row for pid, row in self._alerts_rows.items() if pid in listed}  # the gone, dropped
        self._cards.done()

    def _card(self, player: Player, account: TcgPlusAccount | None) -> ft.Container:
        identity = _Identity.of(player)
        rows: list[ft.Control] = [self._header(player, account, identity)]
        token = self._accounts.token_row(player, account)
        if token is not None:
            rows.append(token)
        for names in FIELD_ROWS:
            cells: list[ft.Control] = [
                ft.Container(self._field(player, name, identity), col=FIELD_COLUMNS) for name in names
            ]
            rows.append(ft.ResponsiveRow(cells, spacing=12, run_spacing=8))
        rows.append(self._alerts_row(player, identity))
        radius = self._s.settings.current.stores.alert_radius_km
        own = self._rules_now.get(player.stored_id, [])
        rows.append(self._rules.section(player.stored_id, own, self._stores_now, radius))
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
        cells: list[ft.Control] = [
            ft.Container(identity.control, col=identity_col),
            ft.Container(actions, col=actions_col),
        ]
        return ft.ResponsiveRow(
            cells,
            spacing=12,
            run_spacing=8,
            vertical_alignment=ft.CrossAxisAlignment.CENTER,
        )

    def _save(self, player: Player, name: str, text: str, identity: _Identity) -> str | None:
        """Check the value on the loop (the reason is returned for the field), then save it on a worker."""
        problem = field_error(name, text, self._s.board.today())
        if problem is not None:
            return problem
        run_off_ui(
            self._page,
            SAVE_THREAD,
            lambda: self._s.players.set_field(player.stored_id, name, text),
            lambda saved, error: self._saved(player.stored_id, name, identity, saved, error),
        )
        return None

    def _saved(
        self, player_id: int, name: str, identity: _Identity, saved: Player | None, error: Exception | None
    ) -> None:
        """On the loop: the field is saved (the card shows the player as saved), or it is not: the cards are built
        again from what is stored, and the reason is shown."""
        if saved is None:
            self._generation += 1
            tk.show_message(self._page, unexpected_text(error), error=True)
            self.refresh()
            return
        identity.show(saved)
        row = self._alerts_rows.get(player_id)
        if row is not None:
            row.adopt(saved, name)
        self._page.update()

    def _field(self, player: Player, name: str, identity: _Identity) -> ft.TextField:
        label = player_field_label(name)
        field, commit = saving_text_setting(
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
            self._add_country(player, field, commit)
        return field

    def _alerts_row(self, player: Player, identity: _Identity) -> ft.ResponsiveRow:
        row = AlertsRow(
            self._page,
            self._s,
            player,
            lambda name, text: self._save(player, name, text, identity),
            self._chat_receiver(player.stored_id),
        )
        self._alerts_rows[player.stored_id] = row
        return row.control

    def _chat_receiver(self, player_id: int) -> Callable[[str], bool]:
        """Where a Detect for this player's chat goes: the card on screen when Telegram answers, not the one pressed."""

        def receive(found: str) -> bool:
            row = self._alerts_rows.get(player_id)
            if row is None:  # the player was deleted while Telegram answered
                logger.info("a chat found for player %d, who is gone: nothing saved", player_id)
                return False
            return row.receive_chat(found)

        return receive

    def _add_phone_country(self, player: Player, phone: ft.TextField, identity: _Identity) -> None:
        """Put the country picker inside the phone field, in front of the dialling code."""

        def pick(country: PhoneCountry) -> None:
            phone.error = self._save(player, "phone_country", country.code, identity)
            if phone.error is None:
                phone.prefix = dial_prefix(country.code)
            phone.update()

        phone.prefix = dial_prefix(player.phone_country)
        phone.prefix_icon = CountryPicker(player.phone_country, pick, tooltip=t("players.phone_country")).control

    def _add_country(self, player: Player, field: ft.TextField, commit: Callable[[], None]) -> None:
        """Country is picked from the flag menu inside the field, never typed, so it always matches the list."""

        def pick(country: PhoneCountry) -> None:
            field.value = country.name
            commit()

        known = country_named(player.country)
        field.read_only = True
        field.hint_text = t("players.pick_from_list")
        field.prefix_icon = CountryPicker(
            known.code if known else "", pick, tooltip=t("players.pick_country"), dial_codes=False
        ).control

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
            ft.FilledTonalButton(
                t("common.delete"), icon=ft.Icons.DELETE, on_click=lambda _: self._delete(player.stored_id)
            ),
            ft.TextButton(t("players.keep"), on_click=lambda _: self._ask(None)),
        ]

    def _add(self, _) -> None:
        """A new player to fill in, written on a worker (the button is dimmed meanwhile)."""
        self._add_button.disabled = True
        self._page.update()
        run_off_ui(self._page, ADD_THREAD, self._s.players.add, lambda _player, error: self._added(error))

    def _added(self, error: Exception | None) -> None:
        self._add_button.disabled = False
        if error is not None:
            tk.show_message(self._page, unexpected_text(error), error=True)
        self.refresh()
        self._page.update()

    def _ask(self, player_id: int | None) -> None:
        self._confirm_delete = player_id
        self._rerender()

    def _delete(self, player_id: int) -> None:
        """Forget the player's TCG+ session and delete the player, on a worker; the player is kept if the session
        can't be forgotten."""
        run_off_ui(
            self._page,
            DELETE_THREAD,
            lambda: self._forget(player_id),
            lambda _, error: self._deleted(error),
            expected=(SecretVaultError,),
        )

    def _forget(self, player_id: int) -> None:
        self._s.entries.sign_out(player_id)  # its TCG+ session must not outlive it
        self._s.players.delete(player_id)

    def _deleted(self, error: Exception | None) -> None:
        if isinstance(error, SecretVaultError):
            tk.show_message(self._page, t("settings.secret.save_failed"), error=True)
        elif error is not None:
            tk.show_message(self._page, unexpected_text(error), error=True)
        else:
            self._confirm_delete = None
        self._rerender()

    def _rerender(self) -> None:
        self.refresh()
