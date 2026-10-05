#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:15.409529
Revised: 2026/10/04 16:56:04.779137
"""

import httpx
import pytest
import respx

from bounty_board.adapters.official_site.client import FetchError, SiteClient
from bounty_board.adapters.official_site.parser import EVENTS_URL
from bounty_board.adapters.official_site.source import OfficialSite
from bounty_board.application.ports.site import SiteLayoutError, SourceError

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
    assert site.regionals_pages(pages) == [
        REG_URL,
        "https://en.onepiece-cardgame.com/events/regional-season2-side.html",
    ]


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
def test_network_failure_becomes_source_error(site):
    respx.get(REG_URL).mock(side_effect=httpx.ConnectError("down"))
    with pytest.raises(SourceError):
        site.fetch_regionals(REG_URL)


@respx.mock
def test_fetch_regionals(site, fixture_html):
    respx.get(REG_URL).respond(200, text=fixture_html("regional.html"))
    assert len(site.fetch_regionals(REG_URL)) == 37


def test_events_url(site):
    assert site.events_url == EVENTS_URL
