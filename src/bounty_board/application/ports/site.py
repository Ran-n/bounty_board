#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.636289
Revised: 2026/10/28 09:30:05.550889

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


class MissingError(SourceError):
    """The source no longer has what was asked for (HTTP 404): removed, or moved."""


class RefusedError(SourceError):
    """The source answered and turned the request down; ``reason()`` says why, in words for the user."""

    def reason(self) -> str:
        return str(self)


@dataclass(frozen=True, slots=True)
class RegionalsPage:
    """What one tournament page lists: its events, and the prize table and pictures they share.

    ``missed`` counts the venues the page names that did not become events: a layout the parser
    doesn't know. It is never silently zero for such a page; the check reports it.
    """

    regionals: list[Regional]
    prizes: PrizeTable = ()
    pictures: PrizeGallery = ()
    missed: int = 0


class EventSource(Protocol):
    @property
    def events_url(self) -> str: ...

    def fetch_event_pages(self) -> list[EventPage]: ...

    def tournament_pages(self, pages: list[EventPage]) -> list[str]:
        """URLs of the pages that may list tournaments with venues (Regionals, Treasure Cups, ...)."""
        ...

    def fetch_regionals(self, page_url: str) -> RegionalsPage: ...

    def fetch_locations(self, page_url: str) -> list[str]:
        """Where the event a page describes takes place, one address per venue; empty when the page doesn't say."""
        ...
