#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.304165
Revised: 2026/10/04 16:55:58.980100

``EventSource`` for the official English site: download with ``SiteClient``,
parse with ``parser``.
"""

import logging

from bounty_board.adapters.official_site.client import SiteClient
from bounty_board.adapters.official_site.parser import (
    EVENTS_URL,
    is_regionals_page,
    parse_event_pages,
    parse_regionals,
)
from bounty_board.application.ports.site import SiteLayoutError
from bounty_board.domain.events import EventPage, Regional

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

    def regionals_pages(self, pages: list[EventPage]) -> list[str]:
        return sorted(p.url for p in pages if is_regionals_page(p.url))

    def fetch_regionals(self, page_url: str) -> list[Regional]:
        regionals = parse_regionals(self._client.fetch(page_url), page_url)
        logger.info("found %d regionals on %s", len(regionals), page_url)
        return regionals
