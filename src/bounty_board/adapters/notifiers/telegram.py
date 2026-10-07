#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.008915
Revised: 2026/10/07 10:03:58.377983

Telegram notifications through the Bot API.

The bot token lives in the credential store. ``find_chat_id`` reads the bot's
recent updates so the user only has to message the bot once and press a button.
"""

import logging

import httpx

from bounty_board.application.ports.notify import Message, NotifyError
from bounty_board.application.ports.settings import TELEGRAM_TOKEN, SecretVault, SecretVaultError
from bounty_board.domain.preferences import Settings
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.adapters.notifiers.telegram")

API = "https://api.telegram.org/bot{token}/{method}"
MAX_TEXT = 4096


class TelegramNotifier:
    channel = "telegram"

    def __init__(self, secrets: SecretVault, client: httpx.Client) -> None:
        self._secrets = secrets
        self._client = client

    def is_enabled(self, settings: Settings) -> bool:
        return settings.telegram.enabled and bool(settings.telegram.chat_id)

    def send(self, message: Message, settings: Settings) -> None:
        text = f"{message.title}\n\n{message.body}"
        if message.link:
            text += f"\n\n{message.link}"
        if len(text) > MAX_TEXT:
            text = text[: MAX_TEXT - 1] + "…"
        self._call(
            "sendMessage", {"chat_id": settings.telegram.chat_id, "text": text, "disable_web_page_preview": True}
        )
        logger.info("telegram message sent: %s", message.title)

    def find_chat_id(self) -> str:
        """Chat ID of the most recent private message to the bot, or ``""`` if none."""
        result = self._call("getUpdates", {"allowed_updates": ["message"]})
        for update in reversed(result):
            chat = (update.get("message") or {}).get("chat") or {}
            if chat.get("id") is not None:
                logger.info("found telegram chat id from update %s", update.get("update_id"))
                return str(chat["id"])
        logger.warning("no messages to the bot found; send it any message first")
        return ""

    def _call(self, method: str, payload: dict) -> list | dict:
        try:
            token = self._secrets.get(TELEGRAM_TOKEN)
        except SecretVaultError as ex:
            raise NotifyError(t("notify.telegram.unreadable", error=ex)) from ex
        if not token:
            raise NotifyError(t("notify.telegram.no_token"))
        try:
            response = self._client.post(API.format(token=token, method=method), json=payload, timeout=30)
            data = response.json()
        except (httpx.HTTPError, ValueError) as ex:
            raise NotifyError(t("notify.telegram.failed", method=method, error=type(ex).__name__)) from ex
        if not data.get("ok"):
            reason = data.get("description", response.status_code)
            raise NotifyError(t("notify.telegram.rejected", method=method, reason=reason))
        return data["result"]
