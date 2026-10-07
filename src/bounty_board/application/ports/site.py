#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.636289
Revised: 2026/10/06 11:33:20.565682

Port: where event data comes from.
"""

from dataclasses import dataclass
from typing import Protocol

from bounty_board.domain.events import EventPage, Regional
from bounty_board.domain.prizes import PrizeGallery, PrizeTable


class SourceError(Exception):
    """The source could not be read."""


class SiteLayoutError(SourceError):
    """The source was read but yielded nothing: its layout probably changed."""


@dataclass(frozen=True, slots=True)
class RegionalsPage:
    """What one tournament page lists: its events, and the prize table and pictures they share."""

    regionals: list[Regional]
    prizes: PrizeTable = ()
    pictures: PrizeGallery = ()


class EventSource(Protocol):
    @property
    def events_url(self) -> str: ...

    def fetch_event_pages(self) -> list[EventPage]: ...

    def tournament_pages(self, pages: list[EventPage]) -> list[str]:
        """URLs of the pages that may list tournaments with venues (Regionals, Treasure Cups, ...)."""
        ...

    def fetch_regionals(self, page_url: str) -> RegionalsPage: ...

    def fetch_location(self, page_url: str) -> str:
        """Where the event a page describes takes place; ``""`` when the page doesn't say."""
        ...
