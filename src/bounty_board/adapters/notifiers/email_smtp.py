#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:24.935600
Revised: 2026/10/27 12:11:17.802898

Email notifications over SMTP with implicit TLS (Gmail: port 465 + app password).
"""

import logging
import smtplib
from email.message import EmailMessage

from bounty_board.application.ports.notify import Message, NotifyError
from bounty_board.application.ports.settings import SMTP_PASSWORD, SecretVault, SecretVaultError
from bounty_board.domain.preferences import Settings
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.adapters.notifiers.email")


class EmailNotifier:
    channel = "email"

    def __init__(self, secrets: SecretVault, smtp_factory=smtplib.SMTP_SSL) -> None:
        self._secrets = secrets
        self._smtp = smtp_factory

    def is_enabled(self, settings: Settings) -> bool:
        e = settings.email
        return e.enabled and bool(e.sender and e.recipient and e.smtp_host)

    def send(self, message: Message, settings: Settings) -> None:
        e = settings.email
        try:
            password = self._secrets.get(SMTP_PASSWORD)
        except SecretVaultError as ex:
            raise NotifyError(t("notify.email.unreadable", error=ex)) from ex
        if not password:
            raise NotifyError(t("notify.email.no_password"))
        mail = EmailMessage()
        mail["Subject"], mail["From"], mail["To"] = message.title, e.sender, e.recipient
        mail.set_content(message.body + (f"\n\n{message.link}\n" if message.link else "\n"))
        try:
            with self._smtp(e.smtp_host, e.smtp_port, timeout=30) as smtp:
                smtp.login(e.sender, password)
                smtp.send_message(mail)
        except (smtplib.SMTPException, OSError) as ex:
            raise NotifyError(t("notify.email.failed", error=ex)) from ex  # no address: the error is logged
        logger.info("email sent: %s", message.title)  # never the address: logs go into diagnostics
