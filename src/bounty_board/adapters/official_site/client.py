#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.159667
Revised: 2026/10/04 16:55:58.832743

HTTP access to the official site.
"""

import logging

import httpx

from bounty_board.application.ports.site import SourceError

logger = logging.getLogger("bounty_board.adapters.official_site.client")

USER_AGENT = "Mozilla/5.0 (bounty_board; OPTCG event watcher)"


class FetchError(SourceError):
    """A page could not be downloaded."""


class SiteClient:
    def __init__(self, client: httpx.Client) -> None:
        self._client = client

    def fetch(self, url: str) -> str:
        try:
            response = self._client.get(url, headers={"User-Agent": USER_AGENT}, timeout=30, follow_redirects=True)
            response.raise_for_status()
        except httpx.HTTPError as ex:
            logger.warning("fetching %s failed: %s", url, ex)
            raise FetchError(f"{url}: {ex}") from ex
        logger.debug("fetched %s (%d bytes)", url, len(response.content))
        return response.text
