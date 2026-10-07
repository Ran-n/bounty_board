#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:17.144140
Revised: 2026/10/06 11:33:21.038903
"""

import datetime as dt

from bounty_board.domain import alerts
from bounty_board.domain.alerts import AlertKind
from bounty_board.domain.events import FieldChange
from tests.fakes import page, regional


def test_new_regional_headline_uses_city():
    a = alerts.new_regional(4, regional(venue="Institución Ferial, N-340, Elx, Spain"))
    assert a.kind is AlertKind.NEW_REGIONAL
    assert a.headline == "NEW REGIONAL: November 28-29, 2026 - Elx, Spain"
    assert a.regional_id == 4 and a.link == "https://reg.test/1"
    assert "Registration: https://reg.test/1" in a.detail


def test_change_alert_lists_old_and_new_values():
    a = alerts.regional_changed(1, regional(), (FieldChange("date_text", "Nov 1", "Nov 8"),), restored=False)
    assert a.kind is AlertKind.REGIONAL_CHANGED and "Date: Nov 1 → Nov 8" in a.detail


def test_restored_alert_is_labelled():
    assert alerts.regional_changed(1, regional(), (), restored=True).headline.startswith("BACK ON THE LIST")


def test_reminder_today_and_later():
    assert "TODAY" in alerts.reminder(1, regional(), 0).headline
    assert "in 5d" in alerts.reminder(1, regional(), 5).headline


def test_registration_opening_mentions_local_time():
    a = alerts.registration_opening(1, regional(), dt.datetime(2026, 8, 2, 7, tzinfo=dt.UTC))
    assert a.kind is AlertKind.REGISTRATION_OPENING and a.headline.startswith("REGISTRATION OPENS")


def test_page_alerts():
    p = page(title="Treasure Cup December 2026", period="December 2026 onwards")
    assert alerts.new_event(p).headline == "NEW: Treasure Cup December 2026 (December 2026 onwards)"
    assert alerts.event_removed(p).kind is AlertKind.EVENT_REMOVED
    assert "Title: A → B" in alerts.event_changed(p, (FieldChange("title", "A", "B"),)).detail
    assert "Location" not in alerts.new_event(p).detail


def test_new_event_says_where_it_is():
    p = page(title="tabletop.me 2026", period="November 6 - 8, 2026")
    a = alerts.new_event(p, "The Concourse Convention Center, Dubai Outlet Mall, Dubai, United Arab Emirates")
    assert a.headline == "NEW: tabletop.me 2026 (November 6 - 8, 2026) - Dubai, United Arab Emirates"
    assert "  Location: The Concourse Convention Center, Dubai Outlet Mall, Dubai, United Arab Emirates\n" in a.detail
    assert a.detail.endswith(p.url)


def test_summary_lists_upcoming_or_says_none():
    s = alerts.summary([page()], [(regional(), "Treasure Cup")])
    assert s.headline == "Watching 1 events, 1 upcoming tournaments"
    assert "IFA, Elx, Spain" in s.detail and "Treasure Cup" in s.detail
    assert "(none listed yet)" in alerts.summary([], []).detail


def test_site_warning_and_test():
    assert alerts.site_warning("boom").detail == "boom"
    assert alerts.test().kind is AlertKind.TEST
