#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:15.188001
Revised: 2026/10/27 12:11:17.944566
"""

import json
import logging
import smtplib
import subprocess
from types import SimpleNamespace
from unittest.mock import MagicMock

import httpx
import pytest
import respx

from bounty_board.adapters.notifiers.email_smtp import EmailNotifier
from bounty_board.adapters.notifiers.telegram import API, TelegramNotifier
from bounty_board.adapters.notifiers.toast import ToastNotifier, toast_xml
from bounty_board.application.ports.notify import Message, NotifyError
from bounty_board.application.ports.settings import SMTP_PASSWORD, TELEGRAM_TOKEN, SecretVaultError
from bounty_board.domain.preferences import Settings
from tests.fakes import FakeVault

MSG = Message("Bounty Board: 2 updates", ("NEW: A", "SOON: B"), "full body", "https://x.test/?a=1&b=2")
TOKEN = "123:abc"


def email_settings() -> Settings:
    s = Settings()
    s.email.enabled, s.email.sender, s.email.recipient = True, "me@x.test", "you@x.test"
    return s


# ---------------------------------------------------------------- toast


def test_toast_xml_escapes_and_limits_lines():
    xml = toast_xml(Message("A & B", tuple(f"line {i}" for i in range(6)), "", "https://x/?a=1&b=2"))
    assert "A &amp; B" in xml and 'launch="https://x/?a=1&amp;b=2"' in xml
    assert "line 3" in xml and "line 4" not in xml and "+2 more" in xml


def test_toast_runs_powershell_and_reports_failure():
    runner = MagicMock(return_value=SimpleNamespace(returncode=0, stderr=""))
    ToastNotifier(runner).send(MSG, Settings())
    args = runner.call_args.args[0]
    assert args[0] == "powershell" and "ToastNotificationManager" in args[-1]

    failing = MagicMock(return_value=SimpleNamespace(returncode=1, stderr="nope"))
    with pytest.raises(NotifyError, match="nope"):
        ToastNotifier(failing).send(MSG, Settings())


def test_toast_missing_powershell_is_a_notify_error():
    with pytest.raises(NotifyError):
        ToastNotifier(MagicMock(side_effect=FileNotFoundError("powershell"))).send(MSG, Settings())
    with pytest.raises(NotifyError):
        ToastNotifier(MagicMock(side_effect=subprocess.TimeoutExpired("ps", 30))).send(MSG, Settings())


def test_toast_enabled_follows_setting():
    assert not ToastNotifier().is_enabled(Settings(toast_enabled=False))


# ---------------------------------------------------------------- email


def test_email_sends_with_saved_password():
    vault = FakeVault()
    vault.set(SMTP_PASSWORD, "app-pass")
    smtp = MagicMock()
    EmailNotifier(vault, smtp).send(MSG, email_settings())
    smtp.assert_called_once_with("smtp.gmail.com", 465, timeout=30)
    session = smtp.return_value.__enter__.return_value
    session.login.assert_called_once_with("me@x.test", "app-pass")
    sent = session.send_message.call_args.args[0]
    assert sent["Subject"] == MSG.title and sent["To"] == "you@x.test" and "full body" in sent.get_content()


@pytest.mark.regression
def test_email_log_leaves_the_addresses_out(caplog):
    """The recipient used to be logged, and logs go whole into Save diagnostics."""
    vault = FakeVault()
    vault.set(SMTP_PASSWORD, "app-pass")
    with caplog.at_level(logging.DEBUG, "bounty_board.adapters.notifiers.email"):
        EmailNotifier(vault, MagicMock()).send(MSG, email_settings())
    assert any("email sent" in r.getMessage() for r in caplog.records)
    assert not any("x.test" in r.getMessage() for r in caplog.records)


def test_email_without_password_fails_clearly():
    with pytest.raises(NotifyError, match="no SMTP password"):
        EmailNotifier(FakeVault(), MagicMock()).send(MSG, email_settings())


def test_email_smtp_failure_is_notify_error():
    vault = FakeVault()
    vault.set(SMTP_PASSWORD, "x")
    smtp = MagicMock()
    smtp.return_value.__enter__.return_value.login.side_effect = smtplib.SMTPAuthenticationError(535, b"bad")
    with pytest.raises(NotifyError, match="SMTP delivery") as raised:
        EmailNotifier(vault, smtp).send(MSG, email_settings())
    assert "x.test" not in str(raised.value)  # the error is logged: no address in it


def test_email_vault_failure_is_notify_error():
    vault = MagicMock()
    vault.get.side_effect = SecretVaultError("locked")
    with pytest.raises(NotifyError, match="locked"):
        EmailNotifier(vault, MagicMock()).send(MSG, email_settings())


def test_email_enabled_needs_addresses():
    s = email_settings()
    assert EmailNotifier(FakeVault()).is_enabled(s)
    s.email.recipient = ""
    assert not EmailNotifier(FakeVault()).is_enabled(s)


# ---------------------------------------------------------------- telegram


@pytest.fixture
def telegram():
    vault = FakeVault()
    vault.set(TELEGRAM_TOKEN, TOKEN)
    with httpx.Client() as client:
        yield TelegramNotifier(vault, client)


def telegram_settings() -> Settings:
    s = Settings()
    s.telegram.enabled, s.telegram.chat_id = True, "42"
    return s


@respx.mock
def test_telegram_send(telegram):
    route = respx.post(API.format(token=TOKEN, method="sendMessage")).respond(200, json={"ok": True, "result": {}})
    telegram.send(MSG, telegram_settings())
    payload = route.calls.last.request.read().decode()
    assert '"chat_id":"42"' in payload and "full body" in payload


@respx.mock
def test_telegram_rejection_and_network_errors(telegram):
    respx.post(API.format(token=TOKEN, method="sendMessage")).respond(
        400, json={"ok": False, "description": "chat not found"}
    )
    with pytest.raises(NotifyError, match="chat not found"):
        telegram.send(MSG, telegram_settings())
    respx.post(API.format(token=TOKEN, method="sendMessage")).mock(side_effect=httpx.ConnectError("down"))
    with pytest.raises(NotifyError) as info:
        telegram.send(MSG, telegram_settings())
    assert TOKEN not in str(info.value)


def test_telegram_without_token():
    with httpx.Client() as client, pytest.raises(NotifyError, match="no Telegram bot token"):
        TelegramNotifier(FakeVault(), client).send(MSG, telegram_settings())


@respx.mock
def test_find_chat_id_uses_latest_message(telegram):
    updates = [
        {"update_id": 1, "message": {"chat": {"id": 11}}},
        {"update_id": 2, "edited_message": {}},
        {"update_id": 3, "message": {"chat": {"id": 33}}},
    ]
    respx.post(API.format(token=TOKEN, method="getUpdates")).respond(200, json={"ok": True, "result": updates})
    assert telegram.find_chat_id() == "33"


@respx.mock
def test_find_chat_id_none(telegram):
    respx.post(API.format(token=TOKEN, method="getUpdates")).respond(200, json={"ok": True, "result": []})
    assert telegram.find_chat_id() == ""


def test_long_telegram_text_is_truncated(telegram):
    with respx.mock:
        route = respx.post(API.format(token=TOKEN, method="sendMessage")).respond(200, json={"ok": True, "result": {}})
        telegram.send(Message("t", (), "x" * 5000, ""), telegram_settings())
        assert len(json.loads(route.calls.last.request.read())["text"]) == 4096
