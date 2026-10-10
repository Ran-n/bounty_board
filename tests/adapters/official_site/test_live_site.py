#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 08:42:52.671783
Revised: 2026/10/09 14:51:29.822772

Contract test against the real official site: every venue every page names must become an event, and
the product list reads in full.

Deselected by default (it needs the network and follows a site that changes);
run it with ``uv run pytest -m live`` before a release and whenever the site
looks different. A failure names the page whose layout the parser doesn't
know, which the app would otherwise only report at run time.
"""

import httpx
import pytest

from bounty_board.adapters.official_site.client import SiteClient
from bounty_board.adapters.official_site.source import OfficialSite

pytestmark = pytest.mark.live


@pytest.fixture(scope="module")
def site():
    with httpx.Client() as client:
        yield OfficialSite(SiteClient(client))


@pytest.fixture(scope="module")
def pages(site):
    return site.fetch_event_pages()


def test_the_events_list_still_has_tournament_pages(site, pages):
    assert pages and site.tournament_pages(pages)


def test_no_tournament_page_names_a_venue_the_parser_misses(site, pages):
    missed = {}
    for url in site.tournament_pages(pages):
        found = site.fetch_regionals(url)
        if found.missed:
            missed[url] = found.missed
    assert missed == {}, f"venues not read (page → count): {missed}"


def test_tournaments_are_found_with_a_region_and_venue(site, pages):
    found = [r for url in site.tournament_pages(pages) for r in site.fetch_regionals(url).regionals]
    assert found
    assert all(r.region and r.venue and r.date_text for r in found)


def test_every_other_page_can_be_located_or_says_nothing(site, pages):
    tournaments = set(site.tournament_pages(pages))
    for p in pages:
        if p.url not in tournaments:
            assert isinstance(site.fetch_locations(p.url), list)


def test_the_product_list_reads_with_titles_categories_and_prices(site):
    products = site.fetch_products()
    assert len(products) > 100
    assert all(p.title and p.link.startswith("https://") for p in products)
    assert {"boosters", "decks", "others"} <= {p.category for p in products}
    assert sum(1 for p in products if p.release_date) > len(products) / 2
    assert sum(1 for p in products if p.price) > len(products) / 2
