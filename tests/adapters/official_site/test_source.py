#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:15.409529
Revised: 2026/10/28 09:30:07.106579
"""

import httpx
import pytest
import respx

from bounty_board.adapters.official_site.client import FetchError, SiteClient
from bounty_board.adapters.official_site.parser import EVENTS_URL
from bounty_board.adapters.official_site.source import OfficialSite
from bounty_board.application.ports.site import MissingError, SiteLayoutError, SourceError

REG_URL = "https://en.onepiece-cardgame.com/events/regional-season2-26-27.html"


@pytest.fixture
def site():
    with httpx.Client() as client:
        yield OfficialSite(SiteClient(client))


@respx.mock
def test_fetch_event_pages(site, fixture_html):
    respx.get(EVENTS_URL).respond(200, text=fixture_html("events.html"))
    pages = site.fetch_event_pages()
    assert len(pages) == 21
    picked = site.tournament_pages(pages)
    assert len(picked) == 16  # every page tagged "Tournament"
    assert REG_URL in picked and "https://en.onepiece-cardgame.com/events/treasure-cup-dec-2026.html" in picked
    assert "https://en.onepiece-cardgame.com/events/pirates-party-vol3-2026.html" not in picked


@respx.mock
def test_empty_events_page_is_a_layout_error(site):
    respx.get(EVENTS_URL).respond(200, text="<html>redesigned</html>")
    with pytest.raises(SiteLayoutError):
        site.fetch_event_pages()


@respx.mock
def test_http_error_becomes_source_error(site):
    respx.get(EVENTS_URL).respond(503)
    with pytest.raises(FetchError) as info:
        site.fetch_event_pages()
    assert isinstance(info.value, SourceError)


@respx.mock
def test_http_error_logs_one_line_with_the_status(site, caplog):
    respx.get(EVENTS_URL).respond(503)
    with pytest.raises(FetchError, match="HTTP 503 Service Unavailable"):
        site.fetch_event_pages()
    assert f"fetching {EVENTS_URL} failed: HTTP 503 Service Unavailable" in caplog.messages


@respx.mock
def test_a_page_that_is_gone_is_a_missing_page(site):
    respx.get(REG_URL).respond(404)
    with pytest.raises(MissingError):
        site.fetch_regionals(REG_URL)


@respx.mock
def test_other_http_errors_are_not_missing_pages(site):
    respx.get(EVENTS_URL).respond(503)
    with pytest.raises(FetchError) as info:
        site.fetch_event_pages()
    assert not isinstance(info.value, MissingError)


@respx.mock
def test_network_failure_becomes_source_error(site):
    respx.get(REG_URL).mock(side_effect=httpx.ConnectError("down"))
    with pytest.raises(SourceError):
        site.fetch_regionals(REG_URL)


@respx.mock
def test_fetch_regionals_with_prizes(site, fixture_html):
    respx.get(REG_URL).respond(200, text=fixture_html("regional.html"))
    found = site.fetch_regionals(REG_URL)
    assert len(found.regionals) == 37
    assert [t.label for t in found.prizes][0] == "Participation"
    assert found.prizes[-1].label == "Champion"
    assert found.pictures[-1].caption == "Promotion Playmat -Regional 26-27 Champion"


@respx.mock
def test_fetch_locations(site, fixture_html):
    url = "https://en.onepiece-cardgame.com/events/02_483.html"
    respx.get(url).respond(200, text=fixture_html("convention.html"))
    assert site.fetch_locations(url) == [
        "The Concourse Convention Center, Dubai Outlet Mall, Dubai, United Arab Emirates"
    ]


@respx.mock
def test_fetch_locations_of_a_page_that_gives_none(site):
    respx.get(REG_URL).respond(200, text="<h3>Rules</h3>")
    assert site.fetch_locations(REG_URL) == []


@respx.mock
def test_fetch_locations_failure_becomes_source_error(site):
    respx.get(REG_URL).respond(500)
    with pytest.raises(SourceError):
        site.fetch_locations(REG_URL)


@respx.mock
def test_fully_read_pages_miss_nothing(site, fixture_html):
    respx.get(REG_URL).respond(200, text=fixture_html("regional.html"))
    assert site.fetch_regionals(REG_URL).missed == 0


@respx.mock
def test_venues_in_an_unknown_layout_are_counted_as_missed(site):
    page = "<table><tr><td>Venue: Hall A, Essen, Germany</td></tr><tr><td>Venue: Hall B, Lyon, France</td></tr></table>"
    respx.get(REG_URL).respond(200, text=page)
    found = site.fetch_regionals(REG_URL)
    assert found.regionals == [] and found.missed == 2


def test_events_url(site):
    assert site.events_url == EVENTS_URL
