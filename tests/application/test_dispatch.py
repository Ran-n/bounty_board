#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:16.774799
Revised: 2026/10/07 10:04:01.560187
"""

from bounty_board.application.dispatch import Dispatcher, compose
from bounty_board.domain import alerts
from tests.fakes import EVENTS_URL, FakeNotifier, page, regional


def test_compose_single_uses_its_link():
    message = compose([alerts.new_regional(1, regional())], EVENTS_URL)
    assert message.title.startswith("Bounty Board: NEW REGIONAL") and message.link == "https://reg.test/1"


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
