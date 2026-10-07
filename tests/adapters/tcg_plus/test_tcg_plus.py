#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.398978
Revised: 2026/10/06 11:06:26.398978

Bandai TCG+ adapter: reading the event list JSON, and the paged, radius-limited
search against the API (mocked with respx).
"""

import datetime as dt
import json
from urllib.parse import parse_qs, urlsplit

import httpx
import pytest
import respx

from bounty_board.adapters.official_site.client import FetchError, SiteClient
from bounty_board.adapters.tcg_plus.parser import ResponseError, parse_event, parse_event_list
from bounty_board.adapters.tcg_plus.source import API_URL, MAX_PAGES, PAGE_SIZE, TcgPlusEvents, search_radius
from bounty_board.application.ports.site import SiteLayoutError
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.pricing import Money
from tests.fakes import MADRID

CENTRE = Coordinates(42.2406, -8.7207)
FIRST, LAST = dt.date(2026, 10, 6), dt.date(2026, 12, 5)


@pytest.fixture
def payload(fixture_html):
    return json.loads(fixture_html("tcg_plus_events.json"))


@pytest.fixture
def tcg():
    with httpx.Client() as client:
        yield TcgPlusEvents(SiteClient(client))


def _raw(**overrides):
    base = {
        "id": 1,
        "organizer_id": 2,
        "organizer_name": "Store",
        "start_datetime": "2026-10-10T17:00:00",
        "timezone": "Europe/Madrid",
    }
    return base | overrides


def _page(events, total):
    return {"success": {"event_list": events, "total": total}}


def test_parses_a_first_come_event(payload):
    events, total = parse_event_list(payload)
    assert total == 4
    e = events[0]
    assert (e.id, e.store_id, e.store_name) == (7566069, 7616, "Dragon Cards")
    assert e.starts_at == dt.datetime(2026, 10, 10, 17, tzinfo=MADRID) and e.starts_at.utcoffset() == dt.timedelta(
        hours=2
    )
    assert e.address == "Rúa do Príncipe 1, 36202 Vigo"
    assert e.coordinates == Coordinates(42.2310, -8.7120)
    assert e.entry_fee == Money(700, "EUR") and e.capacity == 16 and not e.lottery and not e.cancelled
    assert e.registration_opens_at == dt.datetime(2026, 9, 18, 14, tzinfo=dt.UTC)
    assert e.listed_at == dt.datetime(2026, 9, 3, 18, 7, 45, tzinfo=dt.UTC)
    assert e.store_link == "https://www.instagram.com/dragon_cards"
    assert e.series == "[October 2026] OP Store Tournament Event"


def test_parses_a_lottery_event_with_hidden_capacity(payload):
    e = parse_event_list(payload)[0][1]
    assert e.lottery and e.cancelled and e.capacity is None
    assert e.coordinates == Coordinates(42.4300, -8.6440)  # place_geo when event_place_geo is missing
    assert e.entry_fee == Money(1250, "EUR")  # "€" read as EUR
    assert e.address == "Rua Michelena 5, Pontevedra" and e.registration_opens_at is None
    assert e.store_link == "https://hobbyport.test"  # the website wins over social media


def test_skips_online_and_unreadable_events(payload, caplog):
    events, _ = parse_event_list(payload)
    assert [e.id for e in events] == [7566069, 7803030]
    assert "skipped unreadable TCG+ event 7000002" in caplog.text


@pytest.mark.parametrize("geo", [None, {}, {"x": "?", "y": 1}, {"x": 0, "y": 0}, {"x": 95, "y": 1}])
def test_unusable_coordinates_are_left_out(geo):
    assert parse_event(_raw(event_place_geo=geo)).coordinates is None


@pytest.mark.parametrize(
    ("amount", "currency", "fee"),
    [("0.000", "EUR", Money(0, "EUR")), ("5", "gbp", Money(500, "GBP")), ("", "EUR", None), ("5", "", None)],
)
def test_entry_fee(amount, currency, fee):
    assert parse_event(_raw(entryFee=amount, entry_fee_currency_code=currency)).entry_fee == fee


def test_missing_capacity_is_unknown():
    assert parse_event(_raw(max_join_count=0)).capacity is None


@pytest.mark.parametrize("payload", [{}, {"success": {}}, {"success": {"event_list": {}}}, [], {"success": None}])
def test_unexpected_response_shape_is_an_error(payload):
    with pytest.raises(ResponseError):
        parse_event_list(payload)


@pytest.mark.parametrize(("wanted", "asked"), [(1, 5), (5, 5), (6, 10), (25, 25), (30, 50), (50, 50), (80, None)])
def test_search_radius_is_the_smallest_offered_that_covers_it(wanted, asked):
    assert search_radius(wanted) == asked


@respx.mock
def test_search_sends_the_area_and_dates(tcg, payload):
    route = respx.get(API_URL).respond(200, json=payload)
    listing = tcg.search(CENTRE, 20, FIRST, LAST)
    assert listing.complete and [e.id for e in listing.events] == [7566069, 7803030]
    query = parse_qs(urlsplit(str(route.calls[0].request.url)).query)
    assert query["game_title_id"] == ["4"] and query["distance"] == ["25"]
    assert query["current_lat"] == ["42.2406"] and query["current_lng"] == ["-8.7207"]
    assert query["start_date"] == ["2026-10-06"] and query["end_date"] == ["2026-12-05"]
    assert query["offset"] == ["0"] and query["limit"] == [str(PAGE_SIZE)]


@respx.mock
def test_search_reads_every_page(tcg):
    def page(request):
        offset = int(parse_qs(urlsplit(str(request.url)).query)["offset"][0])
        return httpx.Response(200, json=_page([_raw(id=offset + 1)], PAGE_SIZE + 1))

    route = respx.get(API_URL).mock(side_effect=page)
    listing = tcg.search(CENTRE, 25, FIRST, LAST)
    assert route.call_count == 2 and {e.id for e in listing.events} == {1, PAGE_SIZE + 1} and listing.complete


@respx.mock
def test_search_stops_after_max_pages_and_says_so(tcg, caplog):
    route = respx.get(API_URL).respond(200, json=_page([_raw()], 10**6))
    listing = tcg.search(CENTRE, 25, FIRST, LAST)
    assert route.call_count == MAX_PAGES and not listing.complete
    assert "more than" in caplog.text


@respx.mock
def test_search_without_a_matching_radius_sends_none(tcg):
    route = respx.get(API_URL).respond(200, json=_page([], 0))
    tcg.search(CENTRE, 80, FIRST, LAST)
    assert "distance" not in parse_qs(urlsplit(str(route.calls[0].request.url)).query)


@respx.mock
def test_not_json_is_a_layout_error(tcg):
    respx.get(API_URL).respond(200, text="<html>maintenance</html>")
    with pytest.raises(SiteLayoutError, match="TCG\\+ event search"):
        tcg.search(CENTRE, 25, FIRST, LAST)


@respx.mock
def test_blocked_request_is_a_fetch_error(tcg):
    respx.get(API_URL).respond(403, text="Forbidden")
    with pytest.raises(FetchError):
        tcg.search(CENTRE, 25, FIRST, LAST)
