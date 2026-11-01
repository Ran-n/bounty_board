#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.159667
Revised: 2026/11/01 17:05:13.558881

HTTP access to the official site.
"""

import logging

import httpx

from bounty_board.adapters.http_errors import one_line
from bounty_board.adapters.http_identity import USER_AGENT
from bounty_board.application.ports.site import MissingError, SourceError

logger = logging.getLogger("bounty_board.adapters.official_site.client")


class FetchError(SourceError):
    """A page could not be downloaded."""


class PageMissingError(FetchError, MissingError):
    """The page is gone (HTTP 404)."""


class SiteClient:
    def __init__(self, client: httpx.Client) -> None:
        self._client = client

    def fetch(self, url: str) -> str:
        try:
            response = self._client.get(url, headers={"User-Agent": USER_AGENT}, timeout=30, follow_redirects=True)
            response.raise_for_status()
        except httpx.HTTPError as ex:
            reason = one_line(ex)
            logger.warning("fetching %s failed: %s", url, reason)
            missing = isinstance(ex, httpx.HTTPStatusError) and ex.response.status_code == 404
            raise (PageMissingError if missing else FetchError)(f"{url}: {reason}") from ex
        logger.debug("fetched %s (%d bytes)", url, len(response.content))
        return response.text
