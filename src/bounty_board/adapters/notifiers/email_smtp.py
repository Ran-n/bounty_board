#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:24.935600
Revised: 2026/11/02 08:40:57.822418

Email notifications over SMTP with implicit TLS (Gmail: port 465 + app password).
"""

import logging
import smtplib
import ssl
from email.message import EmailMessage

from bounty_board.application.ports.notify import Message, NotifyError
from bounty_board.application.ports.settings import SMTP_PASSWORD, SecretVault, SecretVaultError
from bounty_board.domain.preferences import Settings
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.adapters.notifiers.email")


class EmailNotifier:
    channel = "email"
    per_alert = False

    def __init__(self, secrets: SecretVault, smtp_factory=smtplib.SMTP_SSL) -> None:
        self._secrets = secrets
        self._smtp = smtp_factory

    def is_enabled(self, settings: Settings) -> bool:
        e = settings.email
        return e.enabled and bool(e.sender and e.recipient and e.smtp_host)

    def send(self, message: Message, settings: Settings) -> None:
        self.send_to(settings.email.recipient, message, settings)

    def main_address(self, settings: Settings) -> str:
        return settings.email.recipient if self.is_enabled(settings) else ""

    def send_to(self, address: str, message: Message, settings: Settings) -> None:
        """Mail ``address`` from the SMTP account in settings."""
        e = settings.email
        if not (e.sender and e.smtp_host):
            raise NotifyError(t("notify.email.no_account"))
        try:
            password = self._secrets.get(SMTP_PASSWORD)
        except SecretVaultError as ex:
            logger.error("reading the SMTP password failed: %s", ex)
            raise NotifyError(t("notify.email.unreadable")) from ex
        if not password:
            raise NotifyError(t("notify.email.no_password"))
        mail = EmailMessage()
        try:
            # the title can carry scraped text: line breaks would be header injection, so they collapse to spaces
            mail["Subject"], mail["From"], mail["To"] = " ".join(message.title.split()), e.sender, address
        except ValueError as ex:
            logger.error("email not built: %s", type(ex).__name__)  # never the address
            raise NotifyError(t("notify.email.bad_message")) from ex
        mail.set_content(message.body + (f"\n\n{message.link}\n" if message.link else "\n"))
        try:
            # SMTP_SSL left to itself checks neither the certificate nor the name: a man in the middle read the login
            with self._smtp(e.smtp_host, e.smtp_port, timeout=30, context=ssl.create_default_context()) as smtp:
                smtp.login(e.sender, password)
                smtp.send_message(mail)
        except (smtplib.SMTPException, OSError) as ex:
            # never the exception's text: refusals quote the addresses, and logs go into diagnostics
            logger.error("email delivery failed: %s %s", type(ex).__name__, getattr(ex, "smtp_code", ""))
            raise NotifyError(t(f"notify.email.{_failure(ex)}")) from ex
        logger.info("email sent: %s", message.title)  # never the address: logs go into diagnostics


def _failure(error: OSError) -> str:
    """What went wrong sending, as a ``notify.email.*`` key: smtplib's errors are ``OSError`` too, so they
    are told apart first."""
    if isinstance(error, smtplib.SMTPAuthenticationError):
        return "auth"
    if isinstance(error, (smtplib.SMTPRecipientsRefused, smtplib.SMTPSenderRefused)):
        return "address"
    if isinstance(error, (smtplib.SMTPConnectError, smtplib.SMTPServerDisconnected)):
        return "unreachable"
    if isinstance(error, smtplib.SMTPException):
        return "refused"
    return "unreachable"  # DNS, refused connection, timeout
