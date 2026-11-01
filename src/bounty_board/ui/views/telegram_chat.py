#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 19:45:35.789179
Revised: 2026/11/01 17:05:18.496632

Detecting a Telegram chat ID: fills a chat ID field with the chat of the last
message sent to the app's bot and saves it through the field, for your own
chat (Settings → Notifications) and each player's (Players tab). Telegram is
asked on a thread of its own, the button dimmed meanwhile.
"""

from collections.abc import Callable

import flet as ft

from bounty_board.application.ports.notify import NotifyError
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui, unexpected_text

DETECT_THREAD = "bounty-board-telegram-detect"


def detect_into(page: ft.Page, field: ft.TextField, find: Callable[[], str]) -> Callable[[object], None]:
    """Click handler: ask ``find`` for the last chat, put it in ``field`` and save it, or say why it can't."""

    def detect(e) -> None:
        button = getattr(e, "control", None)  # dimmed while Telegram answers
        if button is not None:
            button.disabled = True
            button.update()

        def done(found: str | None, error: Exception | None) -> None:
            if button is not None:
                button.disabled = False
            if isinstance(error, NotifyError):  # already in words, the details logged by the notifier
                tk.show_message(page, t("settings.channels.telegram_unreachable", error=error), error=True)
            elif error is not None:
                tk.show_message(page, unexpected_text(error), error=True)
            elif not found:
                tk.show_message(page, t("settings.channels.no_messages"), error=True)
            else:
                field.value = found
                field.on_submit(None)
                if field.error is None:
                    tk.show_message(page, t("settings.channels.chat_found"))
            page.update()

        run_off_ui(page, DETECT_THREAD, find, done, expected=(NotifyError,))

    return detect
