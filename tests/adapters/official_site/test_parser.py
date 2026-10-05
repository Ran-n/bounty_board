#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.895018
Revised: 2026/10/04 16:56:04.703639

Parser tests against saved copies of the real pages (tests/fixtures, 2026-10-04).
"""

import pytest

from bounty_board.adapters.official_site.parser import (
    EVENTS_URL,
    is_regionals_page,
    parse_event_pages,
    parse_regionals,
    text_of,
)

REG_URL = "https://en.onepiece-cardgame.com/events/regional-season2-26-27.html"


def test_event_pages_from_fixture(fixture_html):
    pages = parse_event_pages(fixture_html("events.html"))
    assert len(pages) == 21
    first = pages[0]
    assert first.url == "https://en.onepiece-cardgame.com/events/26-27_Finals_Season_2.html"
    assert first.title == "Championship 26-27 Finals Season 2"
    assert first.kind == "Tournament"
    assert first.period == "January 2027"
    assert all("​" not in p.title for p in pages)


def test_regionals_from_fixture(fixture_html):
    regionals = parse_regionals(fixture_html("regional.html"), REG_URL)
    assert len(regionals) == 37
    by_region = {r.region for r in regionals}
    assert by_region == {"North America", "Europe", "Oceania", "Latin America"}
    utrecht = next(r for r in regionals if r.organizer == "CS-International GmbH")
    assert utrecht.date_text == "September 5-6, 2026"
    assert utrecht.venue == "Jaarbeurs Utrecht, Jaarbeursboulevard, Utrecht, Netherlands"
    assert utrecht.link.startswith("https://shop.weeztix.com/")
    assert utrecht.registration_note == "Registration begins 2nd August 9AM(CEST)"
    assert all(r.page_url == REG_URL for r in regionals)


def test_organizer_trailing_space_and_inline_link_text_are_cleaned(fixture_html):
    regionals = parse_regionals(fixture_html("regional.html"), REG_URL)
    assert "PPG Event Management" in {r.organizer for r in regionals}
    assert all("Link:" not in r.venue and not r.venue.endswith(".") for r in regionals)


def test_side_event_page_has_no_regionals(fixture_html):
    assert parse_regionals(fixture_html("regional_side.html"), "x") == []


def test_regional_without_registration_link_falls_back_to_page():
    html = "<h5>Europe</h5><div><h5>Org</h5> Date: May 1, 2026<br> Venue: Hall, Vigo, Spain</div>"
    [r] = parse_regionals(html, "https://p.test")
    assert r.link == "https://p.test" and r.region == "Europe" and r.venue == "Hall, Vigo, Spain"


def test_relative_card_urls_are_made_absolute():
    html = '<a href="/events/x.html" class="linkCard"><h4>X&amp;Y</h4></a>'
    [p] = parse_event_pages(html)
    assert p.url == "https://en.onepiece-cardgame.com/events/x.html" and p.title == "X&Y" and p.period == ""


def test_empty_page_gives_nothing():
    assert parse_event_pages("<html></html>") == []
    assert parse_regionals("<html></html>", EVENTS_URL) == []


@pytest.mark.parametrize(
    ("url", "expected"),
    [
        ("https://x/events/regional-season2-26-27.html", True),
        ("https://x/events/REGIONAL.html", True),
        ("https://x/a", False),
    ],
)
def test_is_regionals_page(url, expected):
    assert is_regionals_page(url) is expected


def test_text_of_breaks_and_entities():
    assert text_of("A<br>B&nbsp;&nbsp;C​</dd>D") == "A\nB C\nD"
