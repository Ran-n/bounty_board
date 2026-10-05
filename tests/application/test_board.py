#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:16.481123
Revised: 2026/10/04 16:56:05.225076
"""

import datetime as dt

from bounty_board.application.board import RECENT
from bounty_board.application.board_filters import UNDATED, RegionalFilter, filter_regionals, group_by_month
from bounty_board.domain.geo import Coordinates
from tests.fakes import REG_URL, page, regional


def seed(wired, *regionals):
    wired.source.pages = [page()]
    wired.source.regionals = {REG_URL: list(regionals)}
    wired.check.run()


def test_views_are_enriched(wired, uow, settings, clock):
    note = "Registration begins 2nd November 9AM(CET)"
    seed(wired, regional(venue="IFA, Elx, Spain", note=note))
    with uow() as u:
        u.venues.put("IFA, Elx, Spain", Coordinates(38.26, -0.70), clock())

    def set_home(s):
        s.home.label, s.home.latitude, s.home.longitude = "Vigo", 42.24, -8.72

    settings.update(set_home)
    [v] = wired.board.regionals()
    assert v.city == "Elx, Spain" and v.span.days == 2
    assert v.registration_opens_at == dt.datetime(2026, 11, 2, 8, tzinfo=dt.UTC)
    assert v.coordinates == Coordinates(38.26, -0.70) and 750 < v.distance_km < 850
    assert v.is_new(clock()) and not v.is_new(clock() + RECENT + dt.timedelta(seconds=1))
    assert not v.is_changed(clock()) and v.days_until(wired.board.today()) == 55


def test_regions_known_first_then_alphabetical(wired):
    seed(
        wired,
        regional(region="Oceania", organizer="A"),
        regional(region="Asia", organizer="B"),
        regional(region="Europe", organizer="C"),
    )
    assert wired.board.regions(wired.board.regionals()) == ["Europe", "Oceania", "Asia"]


def test_calendar_skips_undated(wired):
    seed(wired, regional(), regional(organizer="X", date_text="TBA"))
    text = wired.board.calendar(wired.board.regionals())
    assert text.count("BEGIN:VEVENT") == 1 and "UID:regional-1@bounty_board" in text


def test_notifications_unread_and_mark_read(wired):
    seed(wired, regional())
    assert wired.board.unread_count() == 1
    assert wired.board.mark_all_read() == 1 and wired.board.unread_count() == 0
    assert wired.board.last_run().outcome.ok


def test_filters_and_grouping(wired, clock):
    seed(
        wired,
        regional(organizer="Past", date_text="August 15-16, 2026", venue="Zagreb, Croatia"),
        regional(organizer="Soon", date_text="October 10, 2026", venue="Porto, Portugal"),
        regional(organizer="Later", date_text="November 7-8, 2026", venue="Bordeaux, France"),
        regional(organizer="Undated", date_text="TBA", venue="Somewhere, Spain"),
        regional(organizer="Far", region="Oceania", date_text="October 20, 2026", venue="Sydney, Australia"),
    )
    views, today = wired.board.regionals(), wired.board.today()
    europe = filter_regionals(views, RegionalFilter(regions=frozenset({"Europe"})), today)
    assert [v.regional.organizer for v in europe] == ["Soon", "Later", "Undated"]
    with_past = filter_regionals(views, RegionalFilter(regions=frozenset({"Europe"}), show_past=True), today)
    assert with_past[0].regional.organizer == "Past"
    assert [v.regional.organizer for v in filter_regionals(views, RegionalFilter(query="bordeaux"), today)] == ["Later"]
    assert filter_regionals(views, RegionalFilter(max_distance_km=100), today) == []
    groups = group_by_month(europe)
    assert [label for label, _ in groups] == ["October 2026", "November 2026", UNDATED]
