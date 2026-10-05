#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:13.371864
Revised: 2026/10/04 16:56:03.107607

Settings: notification channels (Windows toast, email, Telegram).

Passwords and tokens go to the OS credential store, never to settings.json;
the fields stay empty and say whether a secret is already saved.
"""

from collections.abc import Callable

import flet as ft

from bounty_board.application.ports.notify import NotifyError
from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.services import AppServices
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.settings.fields import int_setting, saver, section, switch_setting, text_setting

SAVED_HINT = "Saved in Windows Credential Manager (type to replace)"


def channels_section(page: ft.Page, services: AppServices) -> ft.Container:
    settings, setup = services.settings, services.notification_setup
    current = settings.current

    toast = switch_setting("Windows notifications", current.toast_enabled, saver(settings, "toast_enabled"))
    email = ft.Column(
        [
            switch_setting("Email", current.email.enabled, saver(settings, "email.enabled")),
            ft.Row(
                [
                    text_setting("From (SMTP login)", current.email.sender, _ok(saver(settings, "email.sender"))),
                    text_setting("To", current.email.recipient, _ok(saver(settings, "email.recipient"))),
                ],
                wrap=True,
            ),
            ft.Row(
                [
                    text_setting("SMTP host", current.email.smtp_host, _ok(saver(settings, "email.smtp_host"))),
                    int_setting("Port", current.email.smtp_port, 1, 65535, saver(settings, "email.smtp_port")),
                ],
                wrap=True,
            ),
            _secret_field("App password", setup.has_smtp_password, setup.save_smtp_password),
        ],
        spacing=8,
    )
    chat_id = text_setting("Chat ID", current.telegram.chat_id, _ok(saver(settings, "telegram.chat_id")), width=220)

    def detect(_) -> None:
        try:
            found = setup.detect_telegram_chat()
        except NotifyError as ex:
            tk.show_message(page, f"Could not reach Telegram: {ex}", error=True)
            return
        if not found:
            tk.show_message(page, "No messages found. Send your bot any message, then try again.", error=True)
            return
        chat_id.value, chat_id.error = found, None
        tk.show_message(page, "Chat found and saved.")
        page.update()

    telegram = ft.Column(
        [
            switch_setting("Telegram", current.telegram.enabled, saver(settings, "telegram.enabled")),
            _secret_field("Bot token", setup.has_telegram_token, setup.save_telegram_token),
            ft.Row([chat_id, ft.TextButton("Detect from last message", icon=ft.Icons.SEARCH, on_click=detect)]),
        ],
        spacing=8,
    )
    return section(
        "Notifications",
        toast,
        ft.Divider(),
        email,
        ft.Divider(),
        telegram,
        note="Every enabled channel gets each batch of alerts. Use Alerts → Send test notification to try them.",
    )


def _ok(save: Callable[[object], None]) -> Callable[[str], None]:
    """Adapt a plain setter to a text field saver that never rejects."""

    def wrapped(text: str) -> None:
        save(text.strip())

    return wrapped


def _secret_field(label: str, is_saved: Callable[[], bool], store: Callable[[str], None]) -> ft.TextField:
    try:
        hint = SAVED_HINT if is_saved() else "Not saved yet"
    except SecretVaultError as ex:
        hint = f"Credential store unavailable: {ex}"

    def save(text: str) -> str | None:
        try:
            store(text.strip())
        except SecretVaultError as ex:
            return f"Could not save: {ex}"
        return None

    field = text_setting(label, "", save, hint=hint, password=True)
    return field
