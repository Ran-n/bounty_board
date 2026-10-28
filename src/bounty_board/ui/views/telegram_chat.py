#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 19:45:35.789179
Revised: 2026/10/28 10:35:14.561871

Detecting a Telegram chat ID: fills a chat ID field with the chat of the last
message sent to the app's bot and saves it through the field, for your own
chat (Settings → Notifications) and each player's (Players tab).
"""

from collections.abc import Callable

import flet as ft

from bounty_board.application.ports.notify import NotifyError
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk


def detect_into(page: ft.Page, field: ft.TextField, find: Callable[[], str]) -> Callable[[object], None]:
    """Click handler: ask ``find`` for the last chat, put it in ``field`` and save it, or say why it can't."""

    def detect(_) -> None:
        try:
            found = find()
        except NotifyError as ex:  # already in words, the details logged by the notifier
            tk.show_message(page, t("settings.channels.telegram_unreachable", error=ex), error=True)
            return
        if not found:
            tk.show_message(page, t("settings.channels.no_messages"), error=True)
            return
        field.value = found
        field.on_submit(None)
        if field.error is None:
            tk.show_message(page, t("settings.channels.chat_found"))
        page.update()

    return detect
