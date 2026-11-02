#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:16.481123
Revised: 2026/11/02 08:41:07.675913
"""

import datetime as dt
from dataclasses import replace

from bounty_board.application.board import RECENT
from bounty_board.application.board_filters import (
    RegionalFilter,
    filter_regionals,
    group_by_month,
    group_by_place,
    undated_label,
)
from bounty_board.application.players import Players
from bounty_board.domain.geo import Coordinates, Place
from bounty_board.domain.pricing import Money, TicketPrice
from tests.fakes import REG_URL, page, regional


def seed(wired, *regionals):
    wired.source.pages = [page()]
    wired.source.regionals = {REG_URL: list(regionals)}
    wired.check.run()


def test_views_are_enriched(wired, uow, settings, clock):
    note = "Registration begins 2nd November 9AM(CET)"
    seed(wired, regional(venue="IFA, Elx, Spain", note=note))
    with uow() as u:
        u.venues.put("IFA, Elx, Spain", Place(Coordinates(38.26, -0.70)), clock())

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
    assert [label for label, _ in groups] == ["October 2026", "November 2026", undated_label()]


def test_views_carry_price_and_prizes(wired, uow, clock):
    seed(wired, regional())
    [v] = wired.board.regionals()
    assert v.price is None and v.prizes[0].label == "Participation"
    with uow() as u:
        u.prices.put(v.id, TicketPrice(Money(3800, "EUR"), checked_at=clock()))
    [v] = wired.board.regionals()
    assert v.price.money.label() == "€38"


def test_group_by_place_shares_a_pin_per_venue(wired, uow, clock):
    seed(
        wired,
        regional(organizer="A", venue="Jaarbeurs, Utrecht, Netherlands"),
        regional(organizer="B", venue="Jaarbeurs Hall 2, Utrecht, Netherlands"),
        regional(organizer="C", venue="IFA, Elx, Spain"),
        regional(organizer="D", venue="Nowhere"),
    )
    with uow() as u:
        u.venues.put("Jaarbeurs, Utrecht, Netherlands", Place(Coordinates(52.08801, 5.10501)), clock())
        u.venues.put("Jaarbeurs Hall 2, Utrecht, Netherlands", Place(Coordinates(52.08799, 5.10499)), clock())
        u.venues.put("IFA, Elx, Spain", Place(Coordinates(38.26, -0.70)), clock())
    groups = group_by_place(wired.board.regionals())
    assert [[v.regional.organizer for v in g] for g in groups] == [["A", "B"], ["C"]]


def test_country_comes_from_geocoding_else_the_address(wired, uow, clock):
    seed(
        wired,
        regional(organizer="Geo", venue="Hall, Kissimmee, FL 34744"),
        regional(organizer="Text", venue="IFA, Elx, Spain"),
        regional(organizer="Both", venue="Somewhere, Mexico"),
        regional(organizer="None", venue="Official Shop Plano TX"),
    )
    with uow() as u:
        u.venues.put("Hall, Kissimmee, FL 34744", Place(Coordinates(28.3, -81.4), "US"), clock())
        u.venues.put("Somewhere, Mexico", Place(Coordinates(1, 2), "ES"), clock())  # geocoding wins
    countries = {v.regional.organizer: v.country for v in wired.board.regionals()}
    assert countries == {"Geo": "US", "Text": "ES", "Both": "ES", "None": ""}


def test_filter_by_who_is_going(wired, uow, clock):
    seed(
        wired,
        regional(organizer="Ana's", date_text="October 10, 2026"),
        regional(organizer="Both", date_text="October 11, 2026"),
        regional(organizer="Nobody's", date_text="October 12, 2026"),
    )
    players = Players(uow, clock)
    ana, bo = players.add(), players.add()
    views = {v.regional.organizer: v for v in wired.board.regionals()}
    players.set_going(views["Ana's"].id, ana.id, True)
    players.set_going(views["Both"].id, ana.id, True)
    players.set_going(views["Both"].id, bo.id, True)
    views, today = wired.board.regionals(), wired.board.today()

    def shown(going):
        return [v.regional.organizer for v in filter_regionals(views, RegionalFilter(going=going), today)]

    assert shown(None) == ["Ana's", "Both", "Nobody's"]
    assert shown(frozenset({ana.id, bo.id})) == ["Ana's", "Both"]
    assert shown(frozenset({bo.id})) == ["Both"]
    assert shown(frozenset()) == []  # no players to go: nothing is someone's


def test_removed_events_are_hidden_unless_asked_for(wired, clock):
    seed(wired, regional(organizer="Gone", date_text="November 7-8, 2026"))
    [view] = wired.board.regionals()
    removed, today = replace(view, removed_at=clock()), wired.board.today()
    assert filter_regionals([removed], RegionalFilter(), today) == []
    assert filter_regionals([removed], RegionalFilter(show_removed=True), today) == [removed]


def test_every_view_flags_new_and_changed_the_same_way(wired, clock):
    from bounty_board.application.board import RECENT, StoreEventView
    from bounty_board.application.products import ProductView
    from tests.fakes import product, store_event

    now = clock()
    fresh, stale = now - RECENT, now - RECENT - dt.timedelta(seconds=1)
    event = store_event()
    for first_seen, changed, new, edited in [
        (fresh, fresh, True, True),
        (stale, stale, False, False),
        (stale, None, False, False),
    ]:
        store_view = StoreEventView(event, None, False, first_seen, None, changed)
        product_view = ProductView(1, product(), first_seen, changed, announced=True)
        assert (store_view.is_new(now), store_view.is_changed(now)) == (new, edited)
        assert (product_view.is_new(now), product_view.is_changed(now)) == (new, edited)
    unannounced = ProductView(1, product(), fresh, None, announced=False)
    assert not unannounced.is_new(now)
