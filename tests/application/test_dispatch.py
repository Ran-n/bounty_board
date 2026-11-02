#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:16.774799
Revised: 2026/11/02 08:41:07.895901
"""

import logging
import threading

import pytest

from bounty_board.application.dispatch import Dispatcher, compose
from bounty_board.application.ports.notify import NotifyError
from bounty_board.domain import alerts
from tests.fakes import EVENTS_URL, FakeNotifier, page, product, regional


def test_compose_single_uses_its_link():
    message = compose([alerts.new_regional(1, regional())], EVENTS_URL)
    assert message.title.startswith("Bounty Board: NEW REGIONAL") and message.link == "https://reg.test/1"


def test_compose_single_carries_its_picture():
    assert compose([alerts.new_product(product())], EVENTS_URL).image == product().image
    assert compose([alerts.new_product(product()), alerts.test()], EVENTS_URL).image == ""


def test_compose_many_batches():
    message = compose([alerts.new_event(page(), None), alerts.test()], EVENTS_URL)
    assert message.title == "Bounty Board: 2 event updates" and len(message.headlines) == 2
    assert message.body.endswith(f"All events: {EVENTS_URL}")


def test_dispatch_records_each_channel_result(uow, settings, clock, wired):
    good, bad, off = FakeNotifier("toast"), FakeNotifier("email", fail="smtp down"), FakeNotifier("telegram", False)
    result = Dispatcher(uow, [good, bad, off], settings, clock, EVENTS_URL).dispatch([alerts.test(), alerts.test()])
    assert len(result.notification_ids) == 2
    assert [(d.channel, d.ok) for d in result.deliveries] == [("toast", True), ("email", False)]
    assert result.failures[0].error == "smtp down"
    assert len(good.sent) == 1 and off.sent == []
    stored = wired.board.notifications()
    assert all(len(n.deliveries) == 2 for n in stored)


def test_nothing_to_dispatch(uow, settings, clock):
    notifier = FakeNotifier()
    result = Dispatcher(uow, [notifier], settings, clock, EVENTS_URL).dispatch([])
    assert result.notification_ids == () and notifier.sent == []


def test_no_channel_enabled_still_logs(uow, settings, clock, wired):
    result = Dispatcher(uow, [FakeNotifier(enabled=False)], settings, clock, EVENTS_URL).dispatch([alerts.test()])
    assert result.deliveries == () and len(wired.board.notifications()) == 1


def test_record_only(uow, settings, clock, wired):
    notifier = FakeNotifier()
    dispatcher = Dispatcher(uow, [notifier], settings, clock, EVENTS_URL)
    assert dispatcher.record([]) == ()
    assert len(dispatcher.record([alerts.test()])) == 1 and notifier.sent == []


def test_a_per_alert_channel_gets_one_message_per_alert(uow, settings, clock, wired):
    batched, chat = FakeNotifier("email"), FakeNotifier("telegram", per_alert=True)
    batch = [alerts.new_product(product()), alerts.test()]
    result = Dispatcher(uow, [batched, chat], settings, clock, EVENTS_URL).dispatch(batch)
    assert len(batched.sent) == 1 and len(batched.sent[0].headlines) == 2
    assert [m.headlines for m in chat.sent] == [(a.headline,) for a in batch]
    assert chat.sent[0].image == product().image and chat.sent[0].link == product().link
    assert [d.channel for d in result.deliveries] == ["email", "telegram", "telegram"]
    assert all(sorted(d.channel for d in n.deliveries) == ["email", "telegram"] for n in wired.board.notifications())


class _FailsOn(FakeNotifier):
    """A chat channel that can't send one alert (``bad`` headline)."""

    def __init__(self, bad: str) -> None:
        super().__init__("telegram", per_alert=True)
        self.bad = bad

    def send(self, message, settings) -> None:
        if message.headlines == (self.bad,):
            raise NotifyError("photo too big")
        super().send(message, settings)


def test_a_failed_alert_message_is_recorded_on_that_alert_only(uow, settings, clock, wired):
    batch = [alerts.test(), alerts.new_product(product())]
    chat = _FailsOn(batch[0].headline)
    result = Dispatcher(uow, [chat], settings, clock, EVENTS_URL).dispatch(batch)
    assert [d.ok for d in result.deliveries] == [False, True] and len(chat.sent) == 1
    by_title = {n.title: n.deliveries for n in wired.board.notifications()}
    assert [d.ok for d in by_title[batch[0].headline]] == [False]
    assert [d.ok for d in by_title[batch[1].headline]] == [True]


def _meeting(barrier, notifier, method="send"):
    """``notifier``'s ``method`` waits for the other channels: one channel after another breaks the barrier."""
    original = getattr(notifier, method)

    def waiting(*args, **kwargs):
        barrier.wait(timeout=5)
        return original(*args, **kwargs)

    setattr(notifier, method, waiting)


def test_channels_are_sent_to_side_by_side_and_reported_in_their_order(uow, settings, clock, wired):
    toast, email, chat = FakeNotifier("toast"), FakeNotifier("email"), FakeNotifier("telegram")
    barrier = threading.Barrier(3)
    for notifier in (toast, email, chat):
        _meeting(barrier, notifier)
    result = Dispatcher(uow, [toast, email, chat], settings, clock, EVENTS_URL).dispatch([alerts.test()])
    assert [(d.channel, d.ok) for d in result.deliveries] == [("toast", True), ("email", True), ("telegram", True)]


def test_a_per_alert_channel_keeps_its_messages_in_order_while_others_send(uow, settings, clock, wired):
    chat, email = FakeNotifier("telegram", per_alert=True), FakeNotifier("email")
    first, second = alerts.new_product(product()), alerts.test()
    Dispatcher(uow, [chat, email], settings, clock, EVENTS_URL).dispatch([first, second])
    assert [m.headlines for m in chat.sent] == [(first.headline,), (second.headline,)]


class _Broken(FakeNotifier):
    """A notifier with a bug: it raises something other than ``NotifyError``."""

    def send(self, message, settings):
        raise RuntimeError("notifier bug")


@pytest.mark.regression
def test_a_notifier_bug_is_recorded_and_the_other_channels_deliveries_kept(uow, settings, clock, wired, caplog):
    """Sent side by side, a channel's bug raised out of the dispatch: the other channels' messages went out but
    were never recorded on their alerts."""
    good = FakeNotifier("toast")
    result = Dispatcher(uow, [_Broken("email"), good], settings, clock, EVENTS_URL).dispatch([alerts.test()])
    assert [(d.channel, d.ok) for d in result.deliveries] == [("email", False), ("toast", True)]
    assert result.failures[0].error == "Something went wrong inside the app. The details are in the log."
    assert len(good.sent) == 1 and len(wired.board.notifications()[0].deliveries) == 2
    assert "email delivery failed" in caplog.text and "RuntimeError: notifier bug" in caplog.text


class _PlayersDown:
    """Player alerts whose own bug escapes: not a delivery failure, a raised exception."""

    def send(self, alerts, compose, settings):
        raise RuntimeError("players bug")


@pytest.mark.regression
def test_a_failing_job_keeps_the_other_channels_deliveries(uow, settings, clock, wired, caplog):
    """A job that raised made ``dispatch`` throw before the deliveries were recorded: messages already sent got
    no row and the Alerts log showed nothing delivered."""
    good = FakeNotifier("toast")
    dispatcher = Dispatcher(uow, [good], settings, clock, EVENTS_URL, players=_PlayersDown())
    with caplog.at_level(logging.ERROR, "bounty_board.application.dispatch"):
        result = dispatcher.dispatch([alerts.test()])
    assert [(d.channel, d.ok) for d in result.deliveries] == [("toast", True)]
    assert len(good.sent) == 1 and [d.channel for d in wired.board.notifications()[0].deliveries] == ["toast"]
    [record] = [r for r in caplog.records if r.name == "bounty_board.application.dispatch"]
    assert record.levelno == logging.ERROR and record.exc_info and "players bug" in caplog.text


def test_no_failing_job_changes_nothing(uow, settings, clock, wired, caplog):
    with caplog.at_level(logging.ERROR, "bounty_board.application.dispatch"):
        Dispatcher(uow, [FakeNotifier("toast")], settings, clock, EVENTS_URL).dispatch([alerts.test()])
    assert not caplog.records
