#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:21.043955
Revised: 2026/11/02 08:41:12.265584

Telegram: which updates ``find_chat_id`` reads, and answers that are not JSON objects.
"""

import json
import logging

import httpx
import pytest
import respx

from bounty_board.adapters.notifiers.telegram import API, TelegramNotifier
from bounty_board.application.ports.notify import Message, NotifyError
from bounty_board.application.ports.settings import TELEGRAM_TOKEN
from bounty_board.domain.preferences import Settings
from tests.fakes import FakeVault

TOKEN = "123:abc"


@pytest.fixture
def telegram():
    vault = FakeVault()
    vault.set(TELEGRAM_TOKEN, TOKEN)
    with httpx.Client() as client:
        yield TelegramNotifier(vault, client)


@pytest.mark.regression
@respx.mock
def test_find_chat_id_asks_for_the_latest_updates_and_takes_the_highest_id(telegram):
    """getUpdates without an offset returns the OLDEST 100 updates, and the code took the last as the newest."""
    route = respx.post(API.format(token=TOKEN, method="getUpdates")).respond(
        200,
        json={
            "ok": True,
            "result": [
                {"update_id": 9, "message": {"chat": {"id": 99, "type": "private"}}},
                {"update_id": 3, "message": {"chat": {"id": 33, "type": "private"}}},
            ],
        },
    )
    assert telegram.find_chat_id() == "99"
    assert json.loads(route.calls.last.request.content)["offset"] < 0


@respx.mock
def test_find_chat_id_ignores_malformed_updates(telegram):
    respx.post(API.format(token=TOKEN, method="getUpdates")).respond(200, json={"ok": True, "result": ["x", 3]})
    assert telegram.find_chat_id() == ""


@pytest.mark.regression
@respx.mock
@pytest.mark.parametrize("body", [[1, 2], "oops", None, 5])
def test_a_json_answer_that_is_not_an_object_is_a_notify_error(telegram, caplog, body):
    """data.get raised AttributeError on a JSON list or string."""
    respx.post(API.format(token=TOKEN, method="sendMessage")).respond(200, json=body)
    settings = Settings()
    settings.telegram.enabled, settings.telegram.chat_id = True, "42"
    with caplog.at_level(logging.ERROR, logger="bounty_board.adapters.notifiers.telegram"), pytest.raises(NotifyError):
        telegram.send(Message("t", ("h",), "b", ""), settings)
    assert TOKEN not in caplog.text
    assert [r.name for r in caplog.records] == ["bounty_board.adapters.notifiers.telegram"]
