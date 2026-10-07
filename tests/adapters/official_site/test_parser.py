#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.895018
Revised: 2026/10/06 11:33:21.116181

Parser tests against saved copies of the real pages (tests/fixtures, 2026-10-04).
"""

import pytest

from bounty_board.adapters.official_site.parser import (
    EVENTS_URL,
    is_tournament_page,
    parse_event_pages,
    parse_page_location,
    parse_prize_pictures,
    parse_prizes,
    parse_regionals,
)
from bounty_board.domain.prizes import PrizeTier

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


def test_convention_page_is_one_event_at_its_location(fixture_html):
    url = "https://en.onepiece-cardgame.com/events/02_483.html"
    [r] = parse_regionals(fixture_html("convention.html"), url)
    assert r.organizer == "tabletop.me 2026" and r.date_text == "November 6 - 8, 2026"
    assert r.venue == "The Concourse Convention Center, Dubai Outlet Mall, Dubai, United Arab Emirates"
    assert r.region == "Middle East" and r.link == "https://tabletop-me.platinumlist.net/" and r.page_url == url


def test_fest_page_is_one_event_from_its_venue_and_address_lines(fixture_html):
    [r] = parse_regionals(fixture_html("fest.html"), "https://p.test")
    assert r.organizer == "BANDAI CARD GAMES Fest 26-27 in LONDON" and r.date_text == "January 15-17, 2027"
    assert r.venue == "ExCel London Hall 1-11, Royal Victoria Dock, 1 Western Gateway, London E16 1XL"
    assert r.region == "Europe" and r.link == "https://p.test"


def test_location_drops_booth_lines_and_venue_label():
    html = (
        "<h2>Show</h2><h4>Date</h4><p>May 1, 2026</p>"
        "<h4>Location</h4><p>Venue: <br> Hall A<br> Booth: F69<br>Messeplatz 1, Essen, Germany</p><h4>Admission</h4>x"
    )
    assert parse_page_location(html) == "Hall A, Messeplatz 1, Essen, Germany"
    [r] = parse_regionals(html, "https://p.test")
    assert r.venue == "Hall A, Messeplatz 1, Essen, Germany" and r.date_text == "May 1, 2026" and r.organizer == "Show"


def test_listed_events_win_over_page_details():
    html = (
        "<h4>Location</h4><p>Elsewhere, Spain</p><h4>Date</h4><p>May 2, 2026</p>"
        "<h5>Europe</h5><div><h5>Org</h5> Date: May 1, 2026<br> Venue: Hall, Vigo, Spain</div>"
    )
    [r] = parse_regionals(html, "https://p.test")
    assert r.organizer == "Org" and r.venue == "Hall, Vigo, Spain"


def test_page_without_date_or_location_has_no_single_event():
    assert parse_regionals("<h4>Location</h4><p>Hall, Essen, Germany</p>", "x") == []
    assert parse_regionals("<h4>Date</h4><p>May 1, 2026</p>", "x") == []
    assert parse_page_location("<h3>Rules</h3>") == ""


def test_relative_card_urls_are_made_absolute():
    html = '<a href="/events/x.html" class="linkCard"><h4>X&amp;Y</h4></a>'
    [p] = parse_event_pages(html)
    assert p.url == "https://en.onepiece-cardgame.com/events/x.html" and p.title == "X&Y" and p.period == ""


def test_empty_page_gives_nothing():
    assert parse_event_pages("<html></html>") == []
    assert parse_regionals("<html></html>", EVENTS_URL) == []


@pytest.mark.parametrize(
    ("url", "kind", "expected"),
    [
        ("https://x/events/regional-season2-26-27.html", "", True),
        ("https://x/events/REGIONAL.html", "", True),
        ("https://x/events/treasure-cup-dec-2026.html", "Tournament", True),
        ("https://x/events/extra-grand-battle-l-2026.html", "OFFICIAL EVENTS, Tournament", True),
        ("https://x/events/pirates-party.html", "Regularly Held, Beginner", False),
        ("https://x/a", "", False),
    ],
)
def test_is_tournament_page(url, kind, expected):
    from bounty_board.domain.events import EventPage

    assert is_tournament_page(EventPage(url=url, title="t", kind=kind, period="")) is expected


def test_prizes_from_fixture(fixture_html):
    table = parse_prizes(fixture_html("regional.html"))
    assert [t.label for t in table] == [
        "Participation",
        "TOP 512 (When the event is for 1024 players or more)",
        "TOP 256 (When the event is for 512 players or more)",
        "TOP 128",
        "TOP 64",
        "Top 32",
        "Top 16",
        "Top 8",
        "2nd Place",
        "Champion",
    ]
    assert table[0].items[0] == "Regional Participation Pack 2026 Vol.2 x2"
    assert table[-1].items == (
        "Promotion Playmat -Regional 26-27 Champion- x1",
        "Regionals Champion Card Set 26-27 Vol.2 x1",
        "Promotion Sleeve Premium Matte -Roronoa Zoro- x1",
    )


def test_prizes_ignore_captions_without_a_list_and_stop_at_the_next_section():
    page = (
        "<h3>Prize</h3><h4>Champion</h4><ul><li>Playmat</li><li> </li></ul>"
        "<h4>Playmat image</h4><img src=x>"
        "<h3>Side Event</h3><h4>Participation</h4><ul><li>Pack</li></ul>"
    )
    assert parse_prizes(page) == (PrizeTier("Champion", ("Playmat",)),)


def test_no_prize_section():
    assert parse_prizes("<h3>Rules</h3><h4>Top 8</h4><ul><li>x</li></ul>") == ()


def test_prize_pictures_from_fixture(fixture_html):
    gallery = parse_prize_pictures(fixture_html("regional.html"))
    captions = [p.caption for p in gallery]
    assert captions[0] == "Promotion Sleeve Premium Matte -Roronoa Zoro"
    assert captions[-1] == "Promotion Playmat -Regional 26-27 Champion"
    assert "Participation" not in captions  # tier headings have no pictures
    pack = next(p for p in gallery if p.caption == "Event Pack Vol.9")
    assert len(pack.urls) == 5  # the pack, then its featured card list
    assert all(u.startswith("https://en.onepiece-cardgame.com/onepiececg/") for p in gallery for u in p.urls)


def test_prize_pictures_dedupe_and_skip_images_before_any_caption():
    page = (
        '<h3>Prize</h3><img src="/stray.webp"><h4>Playmat</h4>'
        '<a href="/m.webp"><img src="/m.webp"></a><img src="/m.webp"><h4>No image</h4><h3>Next</h3><img src="/x.webp">'
    )
    gallery = parse_prize_pictures(page)
    assert [(p.caption, p.urls) for p in gallery] == [("Playmat", ("https://en.onepiece-cardgame.com/m.webp",))]


def test_no_prize_pictures_without_a_prize_section():
    assert parse_prize_pictures("<h4>Playmat</h4><img src='/m.webp'>") == ()
