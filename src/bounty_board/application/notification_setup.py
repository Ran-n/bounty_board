#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.369640
Revised: 2026/10/27 23:10:36.168928

Use case: configure notification channels (secrets, Telegram chat) and test them.
"""

import logging

from bounty_board.application.dispatch import Dispatcher, DispatchResult
from bounty_board.application.ports.notify import ChatFinder
from bounty_board.application.ports.settings import SMTP_PASSWORD, TELEGRAM_TOKEN, SecretVault
from bounty_board.domain import alerts

logger = logging.getLogger("bounty_board.application.notification_setup")


class NotificationSetup:
    def __init__(self, dispatcher: Dispatcher, vault: SecretVault, chat_finder: ChatFinder) -> None:
        self._dispatcher = dispatcher
        self._vault = vault
        self._chat_finder = chat_finder

    def smtp_password(self) -> str:
        """The saved SMTP password; ``""`` when none. Raises ``SecretVaultError``."""
        return self._vault.get(SMTP_PASSWORD)

    def telegram_token(self) -> str:
        """The saved Telegram bot token; ``""`` when none. Raises ``SecretVaultError``."""
        return self._vault.get(TELEGRAM_TOKEN)

    def save_smtp_password(self, password: str) -> None:
        self._vault.set(SMTP_PASSWORD, password)

    def save_telegram_token(self, token: str) -> None:
        self._vault.set(TELEGRAM_TOKEN, token)

    def find_telegram_chat(self) -> str:
        """Chat ID of the last message sent to the bot, for the field it's detected into to save; ``""`` if there is
        none.

        Raises ``NotifyError`` when Telegram can't be reached or rejects the token.
        """
        return self._chat_finder.find_chat_id()

    def send_player_test(self, player_id: int) -> DispatchResult:
        """A test alert to one player's own email / Telegram only, to check their address works."""
        logger.info("sending test notification to player %d", player_id)
        return self._dispatcher.test_player(player_id)

    def send_test(self) -> DispatchResult:
        logger.info("sending test notification")
        return self._dispatcher.dispatch([alerts.test()])
