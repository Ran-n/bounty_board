#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:15.188001
Revised: 2026/11/02 08:41:06.239620
"""

import json
import logging
import smtplib
import ssl
import subprocess
from types import SimpleNamespace
from unittest.mock import ANY, MagicMock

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
    assert args[0].lower().endswith("powershell.exe") and "ToastNotificationManager" in args[-1]

    failing = MagicMock(return_value=SimpleNamespace(returncode=1, stderr="nope"))
    with pytest.raises(NotifyError, match="Windows didn't show the notification") as raised:
        ToastNotifier(failing).send(MSG, Settings())
    assert "nope" not in str(raised.value)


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
    smtp.assert_called_once_with("smtp.gmail.com", 465, timeout=30, context=ANY)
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
    with pytest.raises(NotifyError, match="didn't accept the address and password") as raised:
        EmailNotifier(vault, smtp).send(MSG, email_settings())
    assert "x.test" not in str(raised.value) and "535" not in str(raised.value)  # the error is logged


@pytest.mark.parametrize(
    ("error", "text"),
    [
        (smtplib.SMTPRecipientsRefused({"a@x.test": (550, b"no")}), "refused an email address"),
        (smtplib.SMTPSenderRefused(550, b"no", "a@x.test"), "refused an email address"),
        (smtplib.SMTPConnectError(421, b"busy"), "Couldn't reach the mail server"),
        (smtplib.SMTPServerDisconnected("gone"), "Couldn't reach the mail server"),
        (TimeoutError("timed out"), "Couldn't reach the mail server"),
        (smtplib.SMTPDataError(554, b"spam"), "The mail server refused the message"),
    ],
)
def test_email_failures_say_what_went_wrong(error, text, caplog):
    vault = FakeVault()
    vault.set(SMTP_PASSWORD, "x")
    smtp = MagicMock()
    smtp.return_value.__enter__.return_value.send_message.side_effect = error
    with pytest.raises(NotifyError, match=text):
        EmailNotifier(vault, smtp).send(MSG, email_settings())
    assert type(error).__name__ in caplog.text


def test_email_vault_failure_is_notify_error():
    vault = MagicMock()
    vault.get.side_effect = SecretVaultError("locked")
    with pytest.raises(NotifyError, match="couldn't be read from Windows Credential Manager"):
        EmailNotifier(vault, MagicMock()).send(MSG, email_settings())


def test_email_to_a_player_uses_the_account_in_settings():
    vault = FakeVault()
    vault.set(SMTP_PASSWORD, "app-pass")
    smtp = MagicMock()
    settings = email_settings()
    settings.email.enabled, settings.email.recipient = False, ""  # the main channel is off: players still get mail
    EmailNotifier(vault, smtp).send_to("ana@x.test", MSG, settings)
    session = smtp.return_value.__enter__.return_value
    session.login.assert_called_once_with("me@x.test", "app-pass")
    assert session.send_message.call_args.args[0]["To"] == "ana@x.test"


def test_email_to_a_player_without_an_account_fails_clearly():
    with pytest.raises(NotifyError, match="no email account"):
        EmailNotifier(FakeVault(), MagicMock()).send_to("ana@x.test", MSG, Settings())


def test_main_addresses_only_while_the_channel_is_on():
    email, telegram = EmailNotifier(FakeVault()), TelegramNotifier(FakeVault(), MagicMock())
    on_email, on_telegram = email_settings(), telegram_settings()
    assert (email.main_address(on_email), telegram.main_address(on_telegram)) == ("you@x.test", "42")
    on_email.email.enabled = on_telegram.telegram.enabled = False
    assert (email.main_address(on_email), telegram.main_address(on_telegram)) == ("", "")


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
def test_telegram_to_a_player_goes_to_their_chat(telegram):
    route = respx.post(API.format(token=TOKEN, method="sendMessage")).respond(200, json={"ok": True, "result": {}})
    telegram.send_to("77", MSG, telegram_settings())
    assert '"chat_id":"77"' in route.calls.last.request.read().decode()


@respx.mock
def test_telegram_rejection_and_network_errors(telegram):
    respx.post(API.format(token=TOKEN, method="sendMessage")).respond(
        400, json={"ok": False, "description": "chat not found"}
    )
    with pytest.raises(NotifyError, match="Telegram can't find that chat"):
        telegram.send(MSG, telegram_settings())
    respx.post(API.format(token=TOKEN, method="sendMessage")).mock(side_effect=httpx.ConnectError("down"))
    with pytest.raises(NotifyError, match="Couldn't reach Telegram") as info:
        telegram.send(MSG, telegram_settings())
    assert TOKEN not in str(info.value)


@respx.mock
@pytest.mark.parametrize(
    ("status", "description", "text"),
    [
        (401, "Unauthorized", "Telegram doesn't accept the bot token"),
        (404, "Not Found", "Telegram doesn't accept the bot token"),
        (403, "Forbidden: bot was blocked by the user", "The bot can't write to that chat"),
        (400, "Bad Request: message is too long", "Telegram refused the message."),
    ],
)
def test_telegram_refusals_say_what_went_wrong(telegram, caplog, status, description, text):
    respx.post(API.format(token=TOKEN, method="sendMessage")).respond(
        status, json={"ok": False, "error_code": status, "description": description}
    )
    with pytest.raises(NotifyError, match=text) as info:
        telegram.send(MSG, telegram_settings())
    assert description not in str(info.value) and description in caplog.text and TOKEN not in caplog.text


def test_telegram_without_token():
    with httpx.Client() as client, pytest.raises(NotifyError, match="no Telegram bot token"):
        TelegramNotifier(FakeVault(), client).send(MSG, telegram_settings())


@respx.mock
def test_find_chat_id_uses_latest_message(telegram):
    updates = [
        {"update_id": 1, "message": {"chat": {"id": 11, "type": "private"}}},
        {"update_id": 2, "edited_message": {}},
        {"update_id": 3, "message": {"chat": {"id": 33, "type": "private"}}},
    ]
    respx.post(API.format(token=TOKEN, method="getUpdates")).respond(200, json={"ok": True, "result": updates})
    assert telegram.find_chat_id() == "33"


@pytest.mark.regression
@respx.mock
def test_find_chat_id_prefers_a_private_chat_to_newer_groups(telegram):
    """The newest chat of any kind was taken, so a group's ID could be saved over the user's own chat."""
    updates = [
        {"update_id": 1, "message": {"chat": {"id": 11, "type": "private"}}},
        {"update_id": 2, "message": {"chat": {"id": -100, "type": "supergroup"}}},
        {"update_id": 3, "message": {"chat": {"id": -200, "type": "group"}}},
    ]
    respx.post(API.format(token=TOKEN, method="getUpdates")).respond(200, json={"ok": True, "result": updates})
    assert telegram.find_chat_id() == "11"


@respx.mock
def test_find_chat_id_takes_the_newest_group_when_no_private_chat_wrote(telegram):
    """Players sharing one chat (a family's group) get their alerts there: a group alone is still found."""
    updates = [
        {"update_id": 1, "message": {"chat": {"id": -100, "type": "supergroup"}}},
        {"update_id": 2, "message": {"chat": {"id": -200, "type": "group"}}},
    ]
    respx.post(API.format(token=TOKEN, method="getUpdates")).respond(200, json={"ok": True, "result": updates})
    assert telegram.find_chat_id() == "-200"


@respx.mock
def test_find_chat_id_none(telegram):
    respx.post(API.format(token=TOKEN, method="getUpdates")).respond(200, json={"ok": True, "result": []})
    assert telegram.find_chat_id() == ""


def test_long_telegram_text_is_truncated(telegram):
    with respx.mock:
        route = respx.post(API.format(token=TOKEN, method="sendMessage")).respond(200, json={"ok": True, "result": {}})
        telegram.send(Message("t", (), "x" * 5000, ""), telegram_settings())
        assert len(json.loads(route.calls.last.request.read())["text"]) == 4096


PICTURE = "https://x.test/op18.webp"
PHOTO_MSG = Message("Bounty Board: NEW PRODUCT", ("NEW PRODUCT",), "short body", "https://x.test/p", PICTURE)
OK = {"ok": True, "result": {}}


def test_only_telegram_sends_alerts_one_by_one():
    assert TelegramNotifier.per_alert and not EmailNotifier.per_alert and not ToastNotifier.per_alert


@respx.mock
def test_telegram_without_a_picture_sends_text_without_preview(telegram):
    route = respx.post(API.format(token=TOKEN, method="sendMessage")).respond(200, json=OK)
    telegram.send(MSG, telegram_settings())
    assert json.loads(route.calls.last.request.read())["link_preview_options"] == {"is_disabled": True}


@respx.mock
def test_telegram_sends_a_picture_as_a_photo_with_the_text_as_caption(telegram):
    photo = respx.post(API.format(token=TOKEN, method="sendPhoto")).respond(200, json=OK)
    text = respx.post(API.format(token=TOKEN, method="sendMessage")).respond(200, json=OK)
    telegram.send(PHOTO_MSG, telegram_settings())
    sent = json.loads(photo.calls.last.request.read())
    assert sent["photo"] == PICTURE and sent["chat_id"] == "42"
    assert sent["caption"] == "Bounty Board: NEW PRODUCT\n\nshort body\n\nhttps://x.test/p"
    assert not text.called


@respx.mock
def test_telegram_sends_the_text_alone_when_the_picture_fails(telegram, caplog):
    respx.post(API.format(token=TOKEN, method="sendPhoto")).respond(
        400, json={"ok": False, "description": "Bad Request: failed to get HTTP URL content"}
    )
    text = respx.post(API.format(token=TOKEN, method="sendMessage")).respond(200, json=OK)
    with caplog.at_level(logging.WARNING, "bounty_board.adapters.notifiers.telegram"):
        telegram.send(PHOTO_MSG, telegram_settings())
    assert "short body" in json.loads(text.calls.last.request.read())["text"]
    assert "failed to get HTTP URL content" in caplog.text


@respx.mock
def test_telegram_text_too_long_for_a_caption_follows_the_photo(telegram):
    photo = respx.post(API.format(token=TOKEN, method="sendPhoto")).respond(200, json=OK)
    text = respx.post(API.format(token=TOKEN, method="sendMessage")).respond(200, json=OK)
    telegram.send(Message("Bounty Board: NEW PRODUCT", (), "x" * 2000, "", PICTURE), telegram_settings())
    assert json.loads(photo.calls.last.request.read())["caption"] == "Bounty Board: NEW PRODUCT"
    assert "x" * 2000 in json.loads(text.calls.last.request.read())["text"]


class _Photos:
    def __init__(self, fail: bool = False) -> None:
        self.fail = fail

    def jpeg(self, url: str) -> bytes:
        if self.fail:
            raise NotifyError(f"picture {url}: unavailable")
        return b"JPEG BYTES"


@respx.mock
def test_telegram_uploads_the_picture_when_it_has_a_photo_source():
    photo = respx.post(API.format(token=TOKEN, method="sendPhoto")).respond(200, json=OK)
    vault = FakeVault()
    vault.set(TELEGRAM_TOKEN, TOKEN)
    with httpx.Client() as client:
        TelegramNotifier(vault, client, photos=_Photos()).send(PHOTO_MSG, telegram_settings())
    request = photo.calls.last.request
    body = request.read()
    assert request.headers["content-type"].startswith("multipart/form-data")
    assert b"JPEG BYTES" in body and b'filename="picture.jpg"' in body and b"short body" in body
    assert PICTURE.encode() not in body.split(b"short body")[0]  # sent as a file, not a URL to fetch


@respx.mock
def test_telegram_sends_the_text_alone_when_the_picture_cant_be_had():
    photo = respx.post(API.format(token=TOKEN, method="sendPhoto")).respond(200, json=OK)
    text = respx.post(API.format(token=TOKEN, method="sendMessage")).respond(200, json=OK)
    vault = FakeVault()
    vault.set(TELEGRAM_TOKEN, TOKEN)
    with httpx.Client() as client:
        TelegramNotifier(vault, client, photos=_Photos(fail=True)).send(PHOTO_MSG, telegram_settings())
    assert not photo.called and "short body" in json.loads(text.calls.last.request.read())["text"]


def _limited(wait: int) -> httpx.Response:
    body = {"ok": False, "error_code": 429, "description": "Too Many Requests", "parameters": {"retry_after": wait}}
    return httpx.Response(429, json=body)


def _telegram(sleeps: list[int], client: httpx.Client) -> TelegramNotifier:
    vault = FakeVault()
    vault.set(TELEGRAM_TOKEN, TOKEN)
    return TelegramNotifier(vault, client, sleep=sleeps.append)


@respx.mock
def test_telegram_waits_out_its_rate_limit_and_sends(caplog):
    route = respx.post(API.format(token=TOKEN, method="sendMessage"))
    route.side_effect = [_limited(3), httpx.Response(200, json=OK)]
    sleeps: list[int] = []
    with httpx.Client() as client, caplog.at_level(logging.WARNING, "bounty_board.adapters.notifiers.telegram"):
        _telegram(sleeps, client).send(MSG, telegram_settings())
    assert sleeps == [3] and route.call_count == 2 and "rate limit" in caplog.text


@respx.mock
def test_telegram_gives_up_on_a_rate_limit_that_lasts():
    route = respx.post(API.format(token=TOKEN, method="sendMessage"))
    route.side_effect = [_limited(1)] * 3
    sleeps: list[int] = []
    with httpx.Client() as client, pytest.raises(NotifyError, match="Telegram is limiting messages"):
        _telegram(sleeps, client).send(MSG, telegram_settings())
    assert sleeps == [1, 1] and route.call_count == 3


@respx.mock
def test_telegram_wont_wait_minutes_for_its_rate_limit():
    route = respx.post(API.format(token=TOKEN, method="sendMessage")).mock(return_value=_limited(600))
    sleeps: list[int] = []
    with httpx.Client() as client, pytest.raises(NotifyError):
        _telegram(sleeps, client).send(MSG, telegram_settings())
    assert sleeps == [] and route.call_count == 1


@pytest.mark.regression
@pytest.mark.parametrize(
    "error",
    [smtplib.SMTPRecipientsRefused({"ana@x.test": (550, b"no")}), smtplib.SMTPSenderRefused(550, b"no", "ana@x.test")],
)
def test_email_refusal_log_keeps_the_addresses_out(error, caplog):
    """The log used to carry the SMTP exception in full, which quotes the players' addresses."""
    vault = FakeVault()
    vault.set(SMTP_PASSWORD, "x")
    smtp = MagicMock()
    smtp.return_value.__enter__.return_value.send_message.side_effect = error
    with pytest.raises(NotifyError):
        EmailNotifier(vault, smtp).send(MSG, email_settings())
    assert type(error).__name__ in caplog.text and "ana@x.test" not in caplog.text


@pytest.mark.regression
def test_a_line_break_in_the_subject_collapses_to_a_space():
    """A line break in the headline (scraped text) used to make EmailMessage raise a bare ValueError."""
    vault = FakeVault()
    vault.set(SMTP_PASSWORD, "x")
    smtp = MagicMock()
    EmailNotifier(vault, smtp).send(Message("Bounty\r\nBoard:  2\nupdates", (), "body", ""), email_settings())
    sent = smtp.return_value.__enter__.return_value.send_message.call_args.args[0]
    assert sent["Subject"] == "Bounty Board: 2 updates"


@pytest.mark.regression
def test_a_line_break_in_the_recipient_is_a_notify_error(caplog):
    """A line break in an address used to escape as a ValueError instead of a NotifyError."""
    vault = FakeVault()
    vault.set(SMTP_PASSWORD, "x")
    smtp = MagicMock()
    with pytest.raises(NotifyError, match="message couldn't be built"):
        EmailNotifier(vault, smtp).send_to("ana@x.test\r\nBcc: z@x.test", MSG, email_settings())
    smtp.assert_not_called()
    assert "ana@x.test" not in caplog.text


def test_telegram_vault_failure_is_notify_error(caplog):
    vault = MagicMock()
    vault.get.side_effect = SecretVaultError("locked")
    with (
        httpx.Client() as client,
        caplog.at_level(logging.ERROR, "bounty_board.adapters.notifiers.telegram"),
        pytest.raises(NotifyError, match="couldn't be read from Windows Credential Manager"),
    ):
        TelegramNotifier(vault, client).send(MSG, telegram_settings())
    assert "locked" in caplog.text


@pytest.mark.regression
def test_email_connection_verifies_the_servers_certificate_and_name():
    """SMTP_SSL without a context checked neither certificate nor host name: a man in the middle read the login."""
    vault = FakeVault()
    vault.set(SMTP_PASSWORD, "app-pass")
    smtp = MagicMock()
    EmailNotifier(vault, smtp).send(MSG, email_settings())
    context = smtp.call_args.kwargs["context"]
    assert context.verify_mode == ssl.CERT_REQUIRED and context.check_hostname is True


def test_email_default_factory_is_smtp_ssl_taking_a_context():
    assert EmailNotifier(FakeVault())._smtp is smtplib.SMTP_SSL
