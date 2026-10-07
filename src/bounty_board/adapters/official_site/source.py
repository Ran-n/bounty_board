#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.304165
Revised: 2026/10/06 11:33:20.495227

``EventSource`` for the official English site: download with ``SiteClient``,
parse with ``parser``.
"""

import logging

from bounty_board.adapters.official_site.client import SiteClient
from bounty_board.adapters.official_site.parser import (
    EVENTS_URL,
    is_tournament_page,
    parse_event_pages,
    parse_page_location,
    parse_prize_pictures,
    parse_prizes,
    parse_regionals,
)
from bounty_board.application.ports.site import RegionalsPage, SiteLayoutError
from bounty_board.domain.events import EventPage

logger = logging.getLogger("bounty_board.adapters.official_site.source")


class OfficialSite:
    def __init__(self, client: SiteClient) -> None:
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
        found = RegionalsPage(parse_regionals(page, page_url), parse_prizes(page), parse_prize_pictures(page))
        logger.info("found %d regionals and %d prize tiers on %s", len(found.regionals), len(found.prizes), page_url)
        return found

    def fetch_location(self, page_url: str) -> str:
        location = parse_page_location(self._client.fetch(page_url))
        logger.info("location of %s: %r", page_url, location)
        return location
