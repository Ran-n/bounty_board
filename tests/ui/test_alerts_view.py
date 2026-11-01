#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 17:00:05.687173
Revised: 2026/11/01 17:05:23.227141

Alerts tab: an icon for every kind of alert, the link of an opened alert,
an alert kind this version doesn't know, and the test notification with no
channel on or a channel failing.
"""

import datetime as dt

import flet as ft
import pytest

from bounty_board.application.ports.store import Delivery, NotificationRecord
from bounty_board.domain.alerts import AlertKind
from bounty_board.ui.views.alerts import DEFAULT_ICON, ICONS, AlertsView
from tests.fakes import START
from tests.ui.conftest import walk

pytestmark = pytest.mark.ui


def _record(kind: str = AlertKind.NEW_PRODUCT.value, link: str = "https://example.test/p", **changes):
    fields = {
        "id": 1,
        "created_at": START - dt.timedelta(hours=2),
        "kind": kind,
        "title": "OP-15 announced",
        "body": "A new booster.",
        "link": link,
        "read": False,
        "deliveries": (Delivery("telegram", False, "timed out"),),
    }
    return NotificationRecord(**(fields | changes))


def _view(fake_page, services, monkeypatch, *records, on_read=None) -> AlertsView:
    monkeypatch.setattr(services.board, "notifications", lambda: list(records))
    view = AlertsView(fake_page, services, on_read)
    view.refresh()
    return view


def _shown(fake_page) -> str:
    return fake_page.show_dialog.call_args.args[0].content.value


def test_every_alert_kind_but_the_summary_and_the_test_has_its_own_icon():
    assert set(AlertKind) - set(ICONS) == {AlertKind.SUMMARY, AlertKind.TEST}


def test_an_opened_alert_shows_its_body_and_opens_its_link(fake_page, services, monkeypatch, browser_catalog):
    view = _view(fake_page, services, monkeypatch, _record())
    view._list.controls[0].on_click(None)
    entry = view._list.controls[0]
    assert any(isinstance(c, ft.Text) and c.value == "A new booster." for c in walk(entry))
    link = next(c for c in walk(entry) if isinstance(c, ft.TextButton))
    link.on_click(None)
    fake_page.run_task.assert_called()  # the browser is launched from the page loop
    icon = next(c for c in walk(entry) if isinstance(c, ft.Icon))
    assert icon.icon == ICONS[AlertKind.NEW_PRODUCT][0]


def test_an_opened_alert_without_a_link_has_no_button(fake_page, services, monkeypatch):
    view = _view(fake_page, services, monkeypatch, _record(link=""))
    view._list.controls[0].on_click(None)
    assert not any(isinstance(c, ft.TextButton) for c in walk(view._list.controls[0]))
    view._list.controls[0].on_click(None)  # and closes again
    assert not any(isinstance(c, ft.Text) and c.value == "A new booster." for c in walk(view._list.controls[0]))


def test_an_alert_kind_from_a_newer_version_gets_the_plain_icon(fake_page, services, monkeypatch):
    view = _view(fake_page, services, monkeypatch, _record(kind="from_the_future"))
    icon = next(c for c in walk(view._list.controls[0]) if isinstance(c, ft.Icon))
    assert icon.icon == DEFAULT_ICON[0]


def test_failed_delivery_chip_says_why(fake_page, services, monkeypatch):
    view = _view(fake_page, services, monkeypatch, _record())
    chip = next(c for c in walk(view._list.controls[0]) if isinstance(c, ft.Container) and c.tooltip)
    assert "timed out" in str(chip.tooltip)


def test_marking_all_read_tells_the_shell(fake_page, services, monkeypatch, seeded):
    told = []
    view = AlertsView(fake_page, services, lambda: told.append(True))
    view.refresh()
    view._mark_all_read(None)
    assert told == [True] and _shown(fake_page) == "Marked 2 alerts as read."


def test_a_test_with_no_channel_on_says_so(fake_page, services, wired):
    wired.notifier.enabled = False
    told = []
    view = AlertsView(fake_page, services, lambda: told.append(True))
    view._send_test(None)
    assert _shown(fake_page) == "Logged, but no channel is enabled. Turn one on in Settings."
    assert not view._test.disabled and told == [True]


def test_a_test_with_a_failing_channel_names_it(fake_page, services, wired):
    wired.notifier.fail = "401 Unauthorized"
    view = AlertsView(fake_page, services)
    view._send_test(None)
    assert "fake: 401 Unauthorized" in _shown(fake_page)


def test_the_test_button_is_usable_again_after_an_error(fake_page, services, monkeypatch):
    def broken():
        raise RuntimeError("database is locked")

    monkeypatch.setattr(services.notification_setup, "send_test", broken)
    view = AlertsView(fake_page, services)
    view._send_test(None)
    assert not view._test.disabled
    assert _shown(fake_page) == "Something went wrong inside the app. The details are in the log."
