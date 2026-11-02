#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/11 17:34:24.916724
Revised: 2026/11/02 08:41:07.566938

Which gone events alert: ended ones follow the ended switch, the rest the removals switch.
"""

import datetime as dt

import pytest

from bounty_board.application.alert_policy import page_alerts, regional_alerts
from bounty_board.domain.diff import Diff, StoredPage, StoredRegional, diff_pages, diff_regionals
from bounty_board.domain.preferences import Settings
from tests.fakes import page, regional

AFTER = dt.date(2026, 12, 1)
"""After the fake regional's November 28-29 and the ended page's period."""
BEFORE = dt.date(2026, 11, 1)
ENDED_PAGE = page(title="Extra Grand Battle", period="September 25 - October 11, 2026")
OPEN_PAGE = page(title="Treasure Cup", period="December 2026 onwards")


def settings(removals: bool = True, ended: bool = False) -> Settings:
    s = Settings()
    s.alerts.removals, s.alerts.ended = removals, ended
    return s


def gone_pages(s: Settings, *pages) -> list[str]:
    previous = {f"https://p.test/{i}": p for i, p in enumerate(pages)}
    return [a.headline for a in page_alerts(Diff(removed=list(previous)), previous, s, AFTER)]


def gone_regional(s: Settings, today: dt.date) -> list[str]:
    return [a.headline for a in regional_alerts(Diff(removed=[7]), [], {7: regional()}, s, today)]


def test_ended_switch_is_off_by_default():
    assert Settings().alerts.ended is False


@pytest.mark.parametrize(
    ("removals", "ended", "expected"),
    [
        (True, False, ["REMOVED: Treasure Cup"]),
        (True, True, ["ENDED: Extra Grand Battle", "REMOVED: Treasure Cup"]),
        (False, True, ["ENDED: Extra Grand Battle"]),
        (False, False, []),
    ],
)
def test_page_switches(removals, ended, expected):
    assert gone_pages(settings(removals, ended), ENDED_PAGE, OPEN_PAGE) == expected


@pytest.mark.parametrize(
    ("removals", "ended", "today", "word"),
    [
        (True, False, BEFORE, "REMOVED"),
        (False, True, AFTER, "ENDED"),
    ],
)
def test_regional_alerts_under_its_own_switch(removals, ended, today, word):
    [headline] = gone_regional(settings(removals, ended), today)
    assert headline.startswith(f"REGIONAL {word}")


@pytest.mark.parametrize(("removals", "ended", "today"), [(True, False, AFTER), (False, True, BEFORE)])
def test_regional_silent_when_its_switch_is_off(removals, ended, today):
    assert gone_regional(settings(removals, ended), today) == []


@pytest.mark.parametrize("changes_on", [True, False])
def test_page_changes_alert_only_while_that_switch_is_on(changes_on):
    s = settings()
    s.alerts.changes = changes_on
    before, after = page(period="October 2026"), page(period="November 2026")
    diff = diff_pages({before.url: StoredPage(before)}, {after.url: after})
    found = page_alerts(diff, {before.url: before}, s, BEFORE)
    assert bool(found) is changes_on


@pytest.mark.parametrize("changes_on", [True, False])
def test_regional_changes_alert_only_while_that_switch_is_on(changes_on):
    s = settings()
    s.alerts.changes = changes_on
    before, after = regional(), regional(date_text="December 5-6, 2026")
    diff = diff_regionals([StoredRegional(7, before)], [after])
    found = regional_alerts(diff, [], {7: before}, s, BEFORE)
    assert bool(found) is changes_on


@pytest.mark.regression
@pytest.mark.parametrize("period", ["Sep 0000", "December - January 0001"])
def test_gone_page_with_an_impossible_year_follows_the_removals_switch(period):
    """``parse_period`` raised ValueError on such years, which would have aborted the whole check."""
    bad = page(title="Odd Cup", period=period)
    assert gone_pages(settings(removals=True, ended=False), bad) == ["REMOVED: Odd Cup"]
    assert gone_pages(settings(removals=False, ended=True), bad) == []


def test_page_on_its_last_day_follows_the_removals_switch_not_the_ended_one():
    previous = {ENDED_PAGE.url: ENDED_PAGE}
    last_day = dt.date(2026, 10, 11)
    s = settings(removals=False, ended=True)
    assert page_alerts(Diff(removed=list(previous)), previous, s, last_day) == []
    assert len(page_alerts(Diff(removed=list(previous)), previous, s, dt.date(2026, 10, 12))) == 1
