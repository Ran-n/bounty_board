#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.008915
Revised: 2026/11/15 00:17:35.685853

Telegram notifications through the Bot API.

The bot token lives in the credential store. ``find_chat_id`` reads the bot's
recent updates so the user only has to message the bot once and press a button.

Each alert is its own message (``per_alert``). One with a picture goes as a
photo, uploaded as a JPEG (``PhotoSource``), with the text as its caption;
text too long for a caption follows the photo (captioned with the title) as a
message of its own. When the picture can't be had or sent, the text is sent
alone. A burst of messages that hits Telegram's rate limit waits as long as
Telegram asks and tries again.
"""

import logging
import time
from typing import Any, Protocol

import httpx

from bounty_board.application.ports.notify import Message, NotifyError
from bounty_board.application.ports.settings import TELEGRAM_TOKEN, SecretVault, SecretVaultError
from bounty_board.domain.preferences import Settings
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.adapters.notifiers.telegram")

API = "https://api.telegram.org/bot{token}/{method}"
MAX_TEXT = 4096
MAX_CAPTION = 1024
TOO_MANY_REQUESTS = 429
UNAUTHORIZED, FORBIDDEN, NOT_FOUND = 401, 403, 404
MAX_WAIT = 60
"""Longest rate-limit wait honoured, in seconds; Telegram asking for more fails the message instead."""
TRIES = 3
RECENT_UPDATES = 100
"""How many of the bot's latest updates ``find_chat_id`` looks through (Telegram's own cap per call)."""


class PhotoSource(Protocol):
    def jpeg(self, url: str) -> bytes:
        """The picture at ``url`` as JPEG bytes; raises ``NotifyError`` when it can't be had."""
        ...


class TelegramNotifier:
    channel = "telegram"
    per_alert = True

    def __init__(
        self, secrets: SecretVault, client: httpx.Client, photos: PhotoSource | None = None, sleep=time.sleep
    ) -> None:
        """Without ``photos``, Telegram fetches each picture from its URL itself."""
        self._secrets = secrets
        self._client = client
        self._photos = photos
        self._sleep = sleep

    def is_enabled(self, settings: Settings) -> bool:
        return settings.telegram.enabled and bool(settings.telegram.chat_id)

    def send(self, message: Message, settings: Settings) -> None:
        self.send_to(settings.telegram.chat_id, message, settings)

    def main_address(self, settings: Settings) -> str:
        return settings.telegram.chat_id if self.is_enabled(settings) else ""

    def send_to(self, address: str, message: Message, settings: Settings) -> None:
        """Send to chat ``address`` through the bot."""
        text = f"{message.title}\n\n{message.body}"
        if message.link:
            text += f"\n\n{message.link}"
        if message.image:
            caption = text if len(text) <= MAX_CAPTION else message.title[:MAX_CAPTION]
            try:
                self._send_photo(address, message.image, caption)
            except NotifyError as ex:
                logger.warning("telegram couldn't send the picture, sending the text alone: %s", ex)
            else:
                logger.info("telegram photo sent: %s", message.title)
                if caption == text:
                    return
        if len(text) > MAX_TEXT:
            text = text[: MAX_TEXT - 1] + "…"
        self._call("sendMessage", {"chat_id": address, "text": text, "link_preview_options": {"is_disabled": True}})
        logger.info("telegram message sent: %s", message.title)

    def _send_photo(self, address: str, image: str, caption: str) -> None:
        payload = {"chat_id": address, "caption": caption}
        if self._photos is None:
            self._call("sendPhoto", payload | {"photo": image})
        else:
            self._call("sendPhoto", payload, files={"photo": ("picture.jpg", self._photos.jpeg(image), "image/jpeg")})

    def find_chat_id(self) -> str:
        """Chat ID of the most recent private message to the bot, else of the most recent group message (players
        sharing one chat, a family's group); ``""`` if none."""
        # without an offset Telegram answers with the OLDEST 100 unconfirmed updates; a negative one counts from the end
        result = self._call("getUpdates", {"allowed_updates": ["message"], "offset": -RECENT_UPDATES})
        updates = [u for u in result if isinstance(u, dict)] if isinstance(result, list) else []
        newest_first = sorted(updates, key=_update_id, reverse=True)
        chats = [(update.get("message") or {}).get("chat") or {} for update in newest_first]
        chats = [c for c in chats if c.get("id") is not None]
        chat = next((c for c in chats if c.get("type") == "private"), chats[0] if chats else None)
        if chat is not None:
            logger.info("found a telegram %s chat", chat.get("type") or "unknown")
            return str(chat["id"])
        logger.warning("no messages to the bot found; send it any message first")
        return ""

    def _call(self, method: str, payload: dict, files: dict | None = None) -> list | dict:
        """``files`` makes it a multipart upload, ``payload`` then going as its form fields."""
        try:
            token = self._secrets.get(TELEGRAM_TOKEN)
        except SecretVaultError as ex:
            logger.error("reading the Telegram bot token failed: %s", ex)
            raise NotifyError(t("notify.telegram.unreadable")) from ex
        if not token:
            raise NotifyError(t("notify.telegram.no_token"))
        response, data = self._post(token, method, payload, files)
        for _ in range(TRIES - 1):
            wait = (data.get("parameters") or {}).get("retry_after")
            if not (data.get("error_code") == TOO_MANY_REQUESTS and isinstance(wait, int) and wait <= MAX_WAIT):
                break
            logger.warning("telegram rate limit hit on %s; waiting %ds", method, wait)
            self._sleep(wait)
            response, data = self._post(token, method, payload, files)
        if not data.get("ok"):
            code = data.get("error_code", response.status_code)
            reason = str(data.get("description", ""))
            logger.error("telegram %s refused: %s %s", method, code, reason)
            raise NotifyError(t(f"notify.telegram.{_refusal(code, reason)}"))
        return data["result"]

    def _post(self, token: str, method: str, payload: dict, files: dict | None) -> tuple[httpx.Response, dict]:
        url = API.format(token=token, method=method)
        try:
            if files:
                response = self._client.post(url, timeout=30, data=payload, files=files)
            else:
                response = self._client.post(url, timeout=30, json=payload)
            data = response.json()
        except (httpx.HTTPError, ValueError) as ex:
            # httpx's error text can carry the request URL, which has the bot token in its path: type only
            logger.error("telegram %s failed: %s", method, type(ex).__name__)
            raise NotifyError(t("notify.telegram.failed")) from ex
        if not isinstance(data, dict):  # a proxy's or an outage page's JSON: not Telegram's envelope
            logger.error("telegram %s answered JSON that is not an object (HTTP %d)", method, response.status_code)
            raise NotifyError(t("notify.telegram.failed"))
        return response, data


def _update_id(update: dict[str, Any]) -> int:
    """The update's ``update_id``, or -1 when Telegram sent none (such updates sort last)."""
    value = update.get("update_id")
    return value if isinstance(value, int) else -1


def _refusal(code: object, reason: str) -> str:
    """Telegram's refusal as a ``notify.telegram.*`` key, from its ``error_code`` and ``description``."""
    if code in (UNAUTHORIZED, NOT_FOUND):  # a wrong token reads as an unknown bot: 401, or 404 on its URL
        return "bad_token"
    if code == FORBIDDEN:
        return "blocked"
    if code == TOO_MANY_REQUESTS:
        return "busy"
    if "chat not found" in reason.lower():
        return "no_chat"
    return "rejected"
