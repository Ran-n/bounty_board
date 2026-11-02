#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:22.845934
Revised: 2026/11/02 08:41:15.232010

Where a player's alert went, in words: the log keeps player IDs only ("email → #3, #4"), the Alerts tab and the
test-send message show the players' names (or "player #3" when one is gone); rows saved by older versions
("email → ana #3") read as they always did.
"""

import pytest

from bounty_board.application.dispatch import DispatchResult
from bounty_board.application.ports.store import Delivery
from bounty_board.ui.formatting import channel_label, player_names
from bounty_board.ui.views.test_result import show_test_result
from tests.ui.conftest import walk
from tests.ui.test_alerts_view import _record, _view

pytestmark = pytest.mark.ui


def test_player_ids_become_the_players_names():
    assert channel_label("email → #3", {3: "ana"}) == "Email → ana"


def test_several_ids_become_several_names():
    assert channel_label("telegram → #3, #4", {3: "ana", 4: "ran"}) == "Telegram → ana, ran"


def test_a_deleted_player_reads_as_player_number():
    assert channel_label("email → #3, #9", {3: "ana"}) == "Email → ana, player #9"


def test_without_any_names_every_id_reads_as_player_number():
    assert channel_label("email → #3") == "Email → player #3"


def test_an_old_label_keeps_the_name_it_was_saved_with():
    assert channel_label("email → ana #3", {3: "someone else"}) == "Email → ana #3"
    assert channel_label("email → ana #3") == "Email → ana #3"


def test_plain_channels_are_unchanged():
    assert channel_label("toast", {1: "x"}) == "Desktop"
    assert channel_label("carrier pigeon") == "carrier pigeon"


def test_a_player_with_no_name_reads_as_player_number():
    assert channel_label("email → #3", {3: ""}) == "Email → player #3"


def test_player_names_use_the_handle(services):
    ana = services.players.add()
    services.players.set_field(ana.id, "username", "ana")
    assert player_names(services.players.all())[ana.id] == "ana"


@pytest.mark.regression
def test_the_alerts_chip_shows_the_players_name_again(fake_page, services, monkeypatch):
    """The log began to keep "email → #3" (IDs only), so the chip read "Email → #3" instead of the name."""
    ana = services.players.add()
    services.players.set_field(ana.id, "username", "ana")
    record = _record(deliveries=(Delivery(f"email → #{ana.id}", True, ""),))
    view = _view(fake_page, services, monkeypatch, record)
    texts = [c.value for c in walk(view._list.controls[0]) if hasattr(c, "value") and isinstance(c.value, str)]
    assert "Email → ana ✓" in texts


def test_the_alerts_chip_of_a_deleted_player(fake_page, services, monkeypatch):
    record = _record(deliveries=(Delivery("email → #77", True, ""),))
    view = _view(fake_page, services, monkeypatch, record)
    texts = [c.value for c in walk(view._list.controls[0]) if hasattr(c, "value") and isinstance(c.value, str)]
    assert "Email → player #77 ✓" in texts


def test_a_test_send_names_the_players(fake_page):
    deliveries = (Delivery("email → #3, #4", True, ""),)
    show_test_result(
        fake_page, DispatchResult(notification_ids=(), deliveries=deliveries), "nowhere", {3: "ana", 4: "ran"}
    )
    assert "Email → ana, ran" in fake_page.show_dialog.call_args.args[0].content.value


def test_a_failed_test_send_names_the_players(fake_page):
    deliveries = (Delivery("telegram → #3", False, "timed out"),)
    show_test_result(fake_page, DispatchResult(notification_ids=(), deliveries=deliveries), "nowhere", {3: "ana"})
    assert "Telegram → ana: timed out" in fake_page.show_dialog.call_args.args[0].content.value
