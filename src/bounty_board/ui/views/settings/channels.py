#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:13.371864
Revised: 2026/11/15 02:47:41.392304

Settings: notification channels (Windows toast, email, Telegram).

Passwords and tokens go to the OS credential store, never to settings.json;
the fields show the saved one masked, with an eye button to reveal it.
"""

import logging
from collections.abc import Callable

import flet as ft

from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.services import AppServices
from bounty_board.i18n import t
from bounty_board.ui.views.settings.fields import (
    Saver,
    int_setting,
    saver,
    saving_text_setting,
    section,
    switch_setting,
    text_setting,
)
from bounty_board.ui.views.telegram_chat import detect_into, saving_into

logger = logging.getLogger("bounty_board.ui.views.settings.channels")


def channels_section(page: ft.Page, services: AppServices) -> ft.Container:
    settings, setup = services.settings, services.notification_setup
    current = settings.current

    toast = switch_setting(t("settings.channels.toast"), current.toast_enabled, saver(settings, "toast_enabled"))
    email = ft.Column(
        [
            switch_setting(t("settings.channels.email"), current.email.enabled, saver(settings, "email.enabled")),
            ft.Row(
                [
                    text_setting(
                        t("settings.channels.from"), current.email.sender, _ok(saver(settings, "email.sender"))
                    ),
                    text_setting(
                        t("settings.channels.to"), current.email.recipient, _ok(saver(settings, "email.recipient"))
                    ),
                ],
                wrap=True,
            ),
            ft.Row(
                [
                    text_setting(
                        t("settings.channels.smtp_host"),
                        current.email.smtp_host,
                        _ok(saver(settings, "email.smtp_host")),
                    ),
                    int_setting(
                        t("settings.channels.port"),
                        current.email.smtp_port,
                        1,
                        65535,
                        saver(settings, "email.smtp_port"),
                    ),
                ],
                wrap=True,
            ),
            _secret_field(t("settings.channels.app_password"), setup.smtp_password, setup.save_smtp_password),
        ],
        spacing=8,
    )
    telegram = ft.Column(
        [
            switch_setting(
                t("settings.channels.telegram"), current.telegram.enabled, saver(settings, "telegram.enabled")
            ),
            _secret_field(t("settings.channels.bot_token"), setup.telegram_token, setup.save_telegram_token),
            _chat_row(
                page,
                t("settings.channels.chat_id"),
                current.telegram.chat_id,
                _ok(saver(settings, "telegram.chat_id")),
                setup.find_telegram_chat,
            ),
        ],
        spacing=8,
    )
    return section(
        t("settings.channels.title"),
        toast,
        ft.Divider(),
        email,
        ft.Divider(),
        telegram,
        note=t("settings.channels.note"),
    )


def _ok(save: Callable[[object], None]) -> Saver:
    """Adapt a plain setter to a text field saver that never rejects."""

    def wrapped(text: str) -> None:
        save(text.strip())

    return wrapped


def _chat_row(page: ft.Page, label: str, value: str, save: Saver, find: Callable[[], str]) -> ft.Row:
    """A chat ID field and a Detect button that fills it with the chat of the last message to the bot (and saves)."""
    field, commit = saving_text_setting(label, value, save, width=260)
    detect = ft.TextButton(
        t("settings.channels.detect"),
        icon=ft.Icons.SEARCH,
        on_click=detect_into(page, find, saving_into(field, commit)),
    )
    return ft.Row([field, detect])


def _secret_field(label: str, read: Callable[[], str], store: Callable[[str], None]) -> ft.TextField:
    """The saved secret, masked until the eye button shows it; editing it saves the new one."""
    saved, helper = "", None
    try:
        saved = read()
        hint = t("settings.secret.not_saved")
        helper = t("settings.secret.saved") if saved else None
    except SecretVaultError as ex:
        logger.error("reading a saved secret failed: %s", ex)
        hint = t("settings.secret.unavailable")

    def save(text: str) -> str | None:
        try:
            store(text.strip())
        except SecretVaultError as ex:
            logger.error("saving a secret failed: %s", ex)
            return t("settings.secret.save_failed")
        return None

    field = text_setting(label, saved, save, hint=hint, password=True)
    field.helper = helper
    return field
