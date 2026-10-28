#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:16.774799
Revised: 2026/10/27 22:36:18.990105
"""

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
