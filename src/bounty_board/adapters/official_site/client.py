#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.159667
Revised: 2026/12/22 23:57:28.544134

HTTP access to the official site.
"""

import logging
from typing import Protocol

import httpx

from bounty_board.adapters import http_retry
from bounty_board.adapters.http_errors import one_line, safe_url
from bounty_board.adapters.http_identity import USER_AGENT
from bounty_board.application.ports.site import MissingError, SourceError

logger = logging.getLogger("bounty_board.adapters.official_site.client")


class FetchError(SourceError):
    """A page could not be downloaded."""


class PageMissingError(FetchError, MissingError):
    """The page is gone (HTTP 404)."""


class PageFetcher(Protocol):
    """What the sources read pages through: ``SiteClient``, or a stand-in that answers with set texts."""

    def fetch(self, url: str) -> str:
        """The page's text; ``FetchError`` when it cannot be downloaded."""
        ...


class SiteClient:
    def __init__(self, client: httpx.Client) -> None:
        self._client = client

    def fetch(self, url: str) -> str:
        """The page's text. URLs are logged and reported without their query, which can hold the user's position."""
        shown = safe_url(url)
        try:
            response = http_retry.send(
                self._client, "GET", url, headers={"User-Agent": USER_AGENT}, timeout=30, follow_redirects=True
            )
            response.raise_for_status()
        except (httpx.HTTPError, httpx.InvalidURL) as ex:  # InvalidURL: a scraped link httpx cannot parse
            reason = one_line(ex)
            logger.warning("fetching %s failed: %s", shown, reason)
            missing = isinstance(ex, httpx.HTTPStatusError) and ex.response.status_code == 404
            # no "from ex": httpx's own text quotes the whole URL, query included, in any traceback logged later
            raise (PageMissingError if missing else FetchError)(f"{shown}: {reason}") from None
        logger.debug("fetched %s (%d bytes)", shown, len(response.content))
        return response.text
