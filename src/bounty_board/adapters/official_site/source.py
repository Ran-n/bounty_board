#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.304165
Revised: 2026/12/22 23:57:29.544668

``EventSource`` and ``ProductSource`` for the official English site: download
with ``SiteClient``, parse with ``parser`` (events) and ``products``.
"""

import logging

from bounty_board.adapters.official_site.client import PageFetcher
from bounty_board.adapters.official_site.parser import (
    EVENTS_URL,
    is_tournament_page,
    parse_event_pages,
    parse_page_locations,
    parse_prize_pictures,
    parse_prizes,
    parse_regionals,
    venue_count,
)
from bounty_board.adapters.official_site.products import (
    PRODUCTS_URL,
    page_count,
    page_url,
    parse_product_page,
    parse_products,
)
from bounty_board.application.fan_out import fan_out
from bounty_board.application.ports.site import RegionalsPage, SiteLayoutError
from bounty_board.domain.events import EventPage
from bounty_board.domain.products import Product, ProductDetails

logger = logging.getLogger("bounty_board.adapters.official_site.source")

MAX_PRODUCT_PAGES = 60
"""Pages of the product list read at most (it had 18 in October 2026), so a broken pager can't loop for long."""
PRODUCT_PAGES_AT_ONCE = 6
"""Pages of the product list read side by side: the same cap a check keeps for the site's event pages."""


class OfficialSite:
    def __init__(self, client: PageFetcher) -> None:
        self._client = client

    @property
    def events_url(self) -> str:
        return EVENTS_URL

    def fetch_event_pages(self) -> list[EventPage]:
        pages = parse_event_pages(self._client.fetch(EVENTS_URL))
        if not pages:
            raise SiteLayoutError(f"no event cards found on {EVENTS_URL}; the site layout may have changed")
        logger.info("found %d event pages", len(pages))
        return pages

    def tournament_pages(self, pages: list[EventPage]) -> list[str]:
        return sorted(p.url for p in pages if is_tournament_page(p))

    def fetch_regionals(self, page_url: str) -> RegionalsPage:
        page = self._client.fetch(page_url)
        regionals = parse_regionals(page, page_url)
        missed = max(0, venue_count(page) - len(regionals))
        found = RegionalsPage(regionals, parse_prizes(page), parse_prize_pictures(page), missed)
        logger.info("found %d regionals and %d prize tiers on %s", len(found.regionals), len(found.prizes), page_url)
        return found

    def fetch_locations(self, page_url: str) -> list[str]:
        locations = parse_page_locations(self._client.fetch(page_url))
        logger.info("locations of %s: %r", page_url, locations)
        return locations

    def fetch_products(self) -> list[Product]:
        first = self._client.fetch(PRODUCTS_URL)
        pages = page_count(first)
        if pages > MAX_PRODUCT_PAGES:
            logger.warning("the product list has %d pages; reading the first %d", pages, MAX_PRODUCT_PAGES)
            pages = MAX_PRODUCT_PAGES
        products = parse_products(first)
        rest = [page_url(number) for number in range(2, pages + 1)]
        for outcome in fan_out(rest, self._client.fetch, PRODUCT_PAGES_AT_ONCE, "product-list"):
            products += parse_products(outcome.result())  # in the site's order; one page failing fails the read
        if not products:
            raise SiteLayoutError(f"no products found on {PRODUCTS_URL}; the site layout may have changed")
        logger.info("found %d products on %d pages", len(products), pages)
        return products

    def fetch_details(self, link: str) -> ProductDetails:
        details = parse_product_page(self._client.fetch(link), link)
        logger.info(
            "product page %s: %d pictures, %d facts, %d lines of text",
            link,
            len(details.pictures),
            len(details.facts),
            len(details.lead),
        )
        return details
