#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.369640
Revised: 2026/10/04 16:56:01.562965

Use case: configure notification channels (secrets, Telegram chat) and test them.
"""

import logging

from bounty_board.application.dispatch import Dispatcher, DispatchResult
from bounty_board.application.ports.notify import ChatFinder
from bounty_board.application.ports.settings import SMTP_PASSWORD, TELEGRAM_TOKEN, SecretVault, SettingsRepository
from bounty_board.domain import alerts

logger = logging.getLogger("bounty_board.application.notification_setup")


class NotificationSetup:
    def __init__(
        self, dispatcher: Dispatcher, vault: SecretVault, chat_finder: ChatFinder, settings: SettingsRepository
    ) -> None:
        self._dispatcher = dispatcher
        self._vault = vault
        self._chat_finder = chat_finder
        self._settings = settings

    def has_smtp_password(self) -> bool:
        return bool(self._vault.get(SMTP_PASSWORD))

    def has_telegram_token(self) -> bool:
        return bool(self._vault.get(TELEGRAM_TOKEN))

    def save_smtp_password(self, password: str) -> None:
        self._vault.set(SMTP_PASSWORD, password)

    def save_telegram_token(self, token: str) -> None:
        self._vault.set(TELEGRAM_TOKEN, token)

    def detect_telegram_chat(self) -> str:
        """Find and save the chat ID of the last message sent to the bot; ``""`` if there is none.

        Raises ``NotifyError`` when Telegram can't be reached or rejects the token.
        """
        chat_id = self._chat_finder.find_chat_id()
        if chat_id:

            def change(s):
                s.telegram.chat_id = chat_id

            self._settings.update(change)
        return chat_id

    def send_test(self) -> DispatchResult:
        logger.info("sending test notification")
        return self._dispatcher.dispatch([alerts.test()])
