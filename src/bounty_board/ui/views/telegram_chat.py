#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 19:45:35.789179
Revised: 2026/11/15 02:47:41.318286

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


def detect_into(page: ft.Page, find: Callable[[], str], receive: Callable[[str], bool]) -> Callable[[object], None]:
    """Click handler: ask ``find`` for the last chat and hand it to ``receive``, which puts it in the field on screen
    and saves it and says whether it was saved (else its field shows why). ``receive`` is looked up when the answer
    comes, not when the button is pressed: a card can be built again while Telegram answers, and the field of the
    press is then no longer shown."""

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
            elif receive(found):
                tk.show_message(page, t("settings.channels.chat_found"))
            page.update()

        run_off_ui(page, DETECT_THREAD, find, done, expected=(NotifyError,))

    return detect


def saving_into(field: ft.TextField, commit: Callable[[], None]) -> Callable[[str], bool]:
    """A receiver for a field that saves on submit (``saving_text_setting``, with its ``commit``): puts the chat in
    it and saves it as typing would; whether it was saved."""

    def receive(found: str) -> bool:
        field.value = found
        commit()
        return field.error is None

    return receive
