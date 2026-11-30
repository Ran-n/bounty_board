#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 19:17:07.382043
Revised: 2026/11/21 19:17:24.359231

Where a player gets the alerts about their own events, on their card in the
Players tab: the email and Telegram switches with the address and chat ID,
Send test, and a warning when a switched-on channel has nowhere to send.
"""

import logging
from collections.abc import Callable

import flet as ft

from bounty_board.application.dispatch import DispatchResult
from bounty_board.application.services import AppServices
from bounty_board.domain.players import Player, player_field_label
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui, unexpected_text
from bounty_board.ui.formatting import player_names
from bounty_board.ui.views.settings.fields import saving_text_setting, text_setting
from bounty_board.ui.views.telegram_chat import detect_into
from bounty_board.ui.views.test_result import show_test_result

logger = logging.getLogger("bounty_board.ui.views.player_alerts_row")

CHANNEL_COLUMNS: ft.ResponsiveNumber = {"xs": 12, "md": 6}
"""Grid width of each alerts channel (its switch, then its field): email on the left half, Telegram on the right, so
neither moves when the other's field shows or hides; one under the other on a narrow window."""
TEST_THREAD = "bounty-board-player-test"
SWITCH_THREAD = "bounty-board-player-switch"


def same_email(a: str, b: str) -> bool:
    return bool(b) and a.strip().casefold() == b.strip().casefold()


class AlertsRow:
    """Where a player gets the alerts about their own events: an email switch and the address, a Telegram switch
    and the chat ID (its search button detects it from the last message to the app's bot), then Send test and a
    warning naming a switched-on channel with nowhere to send. Each field shows only while its switch is on. The
    address starts as the player's Email and follows it until another one is typed; typing their Email back makes
    it follow again."""

    def __init__(
        self,
        page: ft.Page,
        services: AppServices,
        player: Player,
        save: Callable[[str, str], str | None],
        detected: Callable[[str], bool],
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
        self._chat, self._commit_chat = saving_text_setting(
            player_field_label("telegram_chat_id"),
            player.telegram_chat_id,
            lambda text: self._save("telegram_chat_id", text),
            hint=t("players.hint.telegram_chat_id"),
            width=None,
        )
        self._chat.suffix_icon = ft.IconButton(
            ft.Icons.SEARCH,
            tooltip=t("settings.channels.detect"),
            icon_size=18,
            on_click=detect_into(page, services.notification_setup.find_telegram_chat, detected),
        )
        self._test = ft.TextButton(t("players.send_test"), icon=ft.Icons.SEND, on_click=self._send_test)
        self._warning = ft.Text(size=12, color=tk.color("danger"))
        self._footer = ft.Container(
            ft.Row([self._test, self._warning], spacing=12, wrap=True, vertical_alignment=ft.CrossAxisAlignment.CENTER),
            col=12,
        )
        halves: list[ft.Control] = []
        self._cells: dict[str, ft.Container] = {}
        self._switches: dict[str, ft.Switch] = {}
        for name, field in (("email_alerts", self._address), ("telegram_alerts", self._chat)):
            on = getattr(player, name)
            cell = self._cells[name] = ft.Container(field, expand=True, visible=on)
            switch = self._switches[name] = ft.Switch(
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

    def adopt(self, saved: Player, name: str) -> None:
        """Field ``name`` of the player was saved: this card shows the player as saved (an address that follows the
        Email shows the new Email; a chat found by Detect shows the chat that was saved)."""
        self._player = saved
        if name == "email":
            self._follow_email(saved)
        elif name == "telegram_chat_id":
            self._chat.value = saved.telegram_chat_id
        self._check(update=True)

    def _follow_email(self, saved: Player) -> None:
        if not saved.alert_email:
            self._address.value = saved.email
        if saved.email_alerts:  # hidden, the field goes out with its value when its switch shows it
            self._address.update()

    def receive_chat(self, found: str) -> bool:
        """A chat Detect found for this player: put it in this card's field and save it as typing would; whether it
        was saved (else the field says why)."""
        self._chat.value = found
        self._commit_chat()
        return self._chat.error is None

    def _save_address(self, text: str) -> str | None:
        own = self._player.email
        return self._save("alert_email", "" if same_email(text, own) else text)

    def _toggle(self, name: str, on: bool) -> None:
        """Show or hide the channel's field at once and save its switch on a worker; the switch is dimmed meanwhile,
        and put back as it was if the save fails."""
        switch, cell = self._switches[name], self._cells[name]
        switch.disabled = True
        cell.visible = on
        self._check(update=True)
        self._page.update()
        run_off_ui(
            self._page,
            SWITCH_THREAD,
            lambda: self._s.players.set_switch(self._player.stored_id, name, on),
            lambda saved, error: self._switched(name, on, saved, error),
        )

    def _switched(self, name: str, on: bool, saved: Player | None, error: Exception | None) -> None:
        """On the loop: the switch is saved (the card adopts the player), or it is put back and the reason shown."""
        switch, cell = self._switches[name], self._cells[name]
        switch.disabled = False
        if saved is not None:
            self._player = saved
        else:
            switch.value, cell.visible = not on, not on
            tk.show_message(self._page, unexpected_text(error), error=True)
        self._check(update=True)
        self._page.update()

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

    def _send_test(self, _) -> None:
        """Send the test away from the UI (SMTP and Telegram can take a while); Send test is dimmed meanwhile."""
        self._test.disabled = True
        self._test.update()
        player_id = self._player.stored_id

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
