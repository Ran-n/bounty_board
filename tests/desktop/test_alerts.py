#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:43.682847
Revised: 2026/10/10 14:08:43.682847

The Alerts tab: "Send test notification" reaches the alert channels, and
"Mark all read" clears the unread count on the rail.
"""

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import Alerts, go, has_badge, rest

pytestmark = pytest.mark.desktop


@pytest.fixture
def tab(idle):
    go(idle, "alerts")
    return idle


def test_send_test_notification_reaches_the_channels(tab, data):
    sent = len(data.sent())
    tab.click(*Alerts.SEND_TEST)
    wait_until(lambda: len(data.sent()) > sent, "a test notification delivered")


def test_mark_all_read_clears_the_badge(tab, data):
    assert has_badge(tab, tab.shot(settle=0)), "nothing unread to start with"
    tab.click(*Alerts.MARK_ALL_READ)
    wait_until(lambda: data.value("SELECT count(*) FROM notification WHERE read_at IS NULL") == 0, "every alert read")
    rest(tab)
    wait_until(lambda: not has_badge(tab, tab.shot(settle=0.3)), "the badge gone from the rail")
