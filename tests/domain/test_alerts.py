#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:17.144140
Revised: 2026/11/21 18:34:27.469870
"""

import datetime as dt

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain import alerts
from bounty_board.domain.alerts import AlertKind
from bounty_board.domain.dates import parse_period
from bounty_board.domain.events import FieldChange
from tests.fakes import page, product, regional, store_event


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


@pytest.mark.regression
def test_a_tournament_the_next_day_is_said_tomorrow_as_store_events_are():
    """Tournament reminders said "in 1d" where store event and product reminders said "TOMORROW"."""
    assert "TOMORROW" in alerts.reminder(1, regional(), 1).headline


def test_registration_opening_mentions_local_time():
    a = alerts.registration_opening(1, regional(), dt.datetime(2026, 8, 2, 7, tzinfo=dt.UTC))
    assert a.kind is AlertKind.REGISTRATION_OPENING and a.headline.startswith("REGISTRATION OPENS")


def test_page_alerts():
    p = page(title="Treasure Cup December 2026", period="December 2026 onwards")
    assert alerts.event_removed(p, dt.date(2026, 10, 11)).kind is AlertKind.EVENT_REMOVED
    assert "Title: A → B" in alerts.event_changed(p, (FieldChange("title", "A", "B"),)).detail


DUBAI = "The Concourse Convention Center, Dubai Outlet Mall, Dubai, United Arab Emirates"


def test_new_event_says_where_it_is():
    p = page(title="tabletop.me 2026", period="November 6 - 8, 2026")
    a = alerts.new_event(p, [DUBAI])
    assert a.kind is AlertKind.NEW_EVENT and a.page_url == p.url
    assert "tabletop.me 2026" in a.headline and a.headline.endswith("Dubai, United Arab Emirates")
    assert f"  {DUBAI}" in a.detail or DUBAI in a.detail.splitlines()[3]
    assert a.detail.endswith(p.url)


def test_new_event_lists_every_location_and_counts_them_in_the_headline():
    venues = ["5 Woodfield Mall, Schaumburg, IL 60173", "3333 Buford Dr, Buford, GA"]
    a = alerts.new_event(page(), venues)
    lines = a.detail.splitlines()
    assert lines[-3:-1] == [f"    {v}" for v in venues] and lines[-1] == f"  {page().url}"
    assert "Schaumburg" not in a.headline and "2" in a.headline.removeprefix(alerts.new_event(page(), []).headline)


def test_new_event_never_leaves_an_unknown_location_out():
    """A page with no location, or one that couldn't be read, still gets a location line saying so."""
    plain = alerts.new_event(page(), [])
    unread = alerts.new_event(page(), None)
    assert len(plain.detail.splitlines()) == len(unread.detail.splitlines()) == 5
    assert plain.detail != unread.detail
    assert plain.headline == unread.headline


def test_missed_venues_warning_points_at_the_page():
    a = alerts.missed_venues("Finals Season 1", "https://p.test/finals.html", 3)
    assert a.kind is AlertKind.SITE_WARNING and a.page_url == a.link == "https://p.test/finals.html"
    assert "https://p.test/finals.html" in a.detail and "Finals Season 1" in a.headline


def test_summary_lists_upcoming_or_says_none():
    s = alerts.summary([page()], [(regional(), "Treasure Cup")])
    assert s.headline == "Watching 1 event, 1 upcoming tournament"
    assert "IFA, Elx, Spain" in s.detail and "Treasure Cup" in s.detail
    assert "(none listed yet)" in alerts.summary([], []).detail


def test_site_warning_and_test():
    assert alerts.site_warning("boom").detail == "boom"
    assert alerts.test().kind is AlertKind.TEST


def test_new_product_alert_gives_release_price_and_shops():
    a = alerts.new_product(product(tags=("PREMIUM BANDAI",)))
    assert a.kind is AlertKind.NEW_PRODUCT and a.link == product().link
    assert a.headline == "NEW PRODUCT: BOOSTER PACK -THE DOMINANCE OF GOD- [OP-18] - 20 Nov 2026"
    assert "Type: Boosters" in a.detail and "Release: 20 Nov 2026" in a.detail
    assert "Price: USD $4.99 per pack" in a.detail and "Sold at: PREMIUM BANDAI" in a.detail
    assert a.regional_id is None and a.store_event_id is None


def test_new_product_alert_says_when_release_date_and_price_are_unknown():
    a = alerts.new_product(product(release_date=None, price=""))
    assert a.headline.endswith("release date not announced")
    assert "Release: release date not announced" in a.detail and "Price:" not in a.detail and "Sold at:" not in a.detail


def test_product_release_alerts_say_when_and_point_at_the_product():
    soon = alerts.product_release_soon(7, product(), 3)
    assert soon.kind is AlertKind.PRODUCT_RELEASE_SOON and soon.product_id == 7
    assert soon.headline == f"SOON (in 3d): {product().title} - 20 Nov 2026"
    assert "TOMORROW" in alerts.product_release_soon(7, product(), 1).headline
    out = alerts.product_released(7, product())
    assert out.kind is AlertKind.PRODUCT_RELEASED and out.product_id == 7 and out.link == product().link
    assert out.headline.startswith("OUT TODAY: ") and "Release: 20 Nov 2026" in out.detail


def test_product_changed_alert_shows_values_as_the_user_reads_them():
    changes = (FieldChange("category", "others", "decks"), FieldChange("release_date", "", "2026-12-04"))
    a = alerts.product_changed(product(), changes)
    assert a.kind is AlertKind.PRODUCT_CHANGED and a.headline.startswith("PRODUCT CHANGED: ")
    assert "Category: Other → Decks" in a.detail and "Release date: (empty) → 04 Dec 2026" in a.detail


def test_product_alerts_carry_the_product_picture():
    changed = alerts.product_changed(product(), (FieldChange("price", "", "USD $5"),))
    made = [alerts.new_product(product()), changed, alerts.product_release_soon(7, product(), 3)]
    assert {a.image for a in made + [alerts.product_released(7, product())]} == {product().image}
    assert alerts.new_regional(4, regional()).image == "" and alerts.test().image == ""


EXTRA_BATTLE = "September 25 - October 11, 2026"


@pytest.mark.parametrize("today", [dt.date(2026, 10, 12), dt.date(2026, 10, 13)])
def test_event_gone_after_its_last_day_is_said_ended(today):
    p = page(title="Extra Grand Battle", period=EXTRA_BATTLE)
    a = alerts.event_removed(p, today)
    assert a.kind is AlertKind.EVENT_REMOVED and a.headline == "ENDED: Extra Grand Battle"
    lines = a.detail.splitlines()
    assert lines[0] == "EVENT ENDED: Extra Grand Battle"
    assert lines[1].startswith("  Why: its dates ended on ") and "Nothing to do" in lines[1]
    assert lines[-1] == f"  {p.url}"


@pytest.mark.parametrize("period", [EXTRA_BATTLE, "December 2026 onwards", ""])
def test_event_gone_before_its_end_or_without_one_is_said_removed_with_why(period):
    a = alerts.event_removed(page(title="Treasure Cup", period=period), dt.date(2026, 10, 10))
    assert a.headline == "REMOVED: Treasure Cup"
    lines = a.detail.splitlines()
    assert lines[0] == "EVENT REMOVED: Treasure Cup" and lines[1].startswith("  Why: ") and "cancelled" in lines[1]


@pytest.mark.regression
@pytest.mark.parametrize("period", ["Sep - Oct, 2026", "September 2026"])
def test_event_gone_after_a_period_given_to_the_month_is_said_ended(period):
    """Pages naming only months were never seen as ended: reported as removed, behind the removals switch."""
    a = alerts.event_removed(page(title="Treasure Cup", period=period), dt.date(2026, 11, 2))
    assert a.headline == "ENDED: Treasure Cup"


def test_event_gone_within_the_last_month_of_its_period_is_said_removed():
    a = alerts.event_removed(page(title="Treasure Cup", period="Sep - Oct, 2026"), dt.date(2026, 10, 30))
    assert a.headline == "REMOVED: Treasure Cup"


def test_tournament_gone_after_its_dates_is_said_ended():
    a = alerts.regional_removed(4, regional(), dt.date(2026, 11, 30))
    assert a.kind is AlertKind.REGIONAL_REMOVED and a.headline.startswith("REGIONAL ENDED: ")
    assert a.detail.splitlines()[1].startswith("  Why: its dates ended on ") and a.regional_id == 4


def test_tournament_gone_before_its_dates_is_said_removed_with_why():
    a = alerts.regional_removed(4, regional(), dt.date(2026, 11, 28), "Treasure Cup")
    assert a.headline.startswith("TREASURE CUP REMOVED: ")
    assert "cancelled" in a.detail.splitlines()[1] and a.link == "https://reg.test/1"


@pytest.mark.regression
def test_event_on_its_last_day_is_not_ended_and_agrees_with_period_has_ended():
    """``ended_on`` used ``end <= today`` while ``Period.has_ended`` used ``end < today``: an event on its last day was
    ended for one and still on for the other."""
    last = dt.date(2026, 10, 11)
    period = parse_period(EXTRA_BATTLE)
    assert not period.has_ended(last) and alerts.ended_on(EXTRA_BATTLE, last) is None
    assert alerts.event_removed(page(period=EXTRA_BATTLE), last).headline.startswith("REMOVED")
    day_after = last + dt.timedelta(days=1)
    assert period.has_ended(day_after) and alerts.ended_on(EXTRA_BATTLE, day_after) == last


@pytest.mark.property
@given(st.dates(min_value=dt.date(2000, 1, 1), max_value=dt.date(2040, 1, 1)))
def test_ended_on_agrees_with_period_has_ended_on_every_day(today):
    period = parse_period(EXTRA_BATTLE)
    assert (alerts.ended_on(EXTRA_BATTLE, today) is not None) == period.has_ended(today)


@pytest.mark.parametrize("text", ["Sep 0000", "Sep - Oct, 0000", "December - January 0001"])
def test_gone_events_with_an_impossible_year_do_not_crash_and_are_said_removed(text):
    today = dt.date(2026, 11, 1)
    assert alerts.ended_on(text, today) is None
    assert alerts.event_removed(page(period=text), today).headline.startswith("REMOVED")
    assert alerts.regional_removed(4, regional(date_text=text), today).headline.startswith("REGIONAL REMOVED")


def test_an_automatic_entry_alert_lists_each_player_and_says_when_late():
    e = store_event(5)
    alert = alerts.auto_entry(e, ["Alba: entered.", "Lago: on the waiting list."], [1, 2])
    assert alert.kind is alerts.AlertKind.AUTO_ENTRY and alert.store_event_id == 5 and alert.player_ids == (1, 2)
    assert alert.headline.startswith("AUTO-ENTRY: Dragon Cards") and alert.link == e.link
    assert alert.detail.endswith("  Alba: entered.\n  Lago: on the waiting list.")
    assert "Late" not in alert.detail
    late = alerts.auto_entry(e, ["Alba: entered."], [1], late=True)
    assert "  Late: the app wasn't running when registration opened.\n  Alba: entered." in late.detail
