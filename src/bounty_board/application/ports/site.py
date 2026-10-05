#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.636289
Revised: 2026/10/04 16:56:00.768420

Port: where event data comes from.
"""

from typing import Protocol

from bounty_board.domain.events import EventPage, Regional


class SourceError(Exception):
    """The source could not be read."""


class SiteLayoutError(SourceError):
    """The source was read but yielded nothing: its layout probably changed."""


class EventSource(Protocol):
    @property
    def events_url(self) -> str: ...

    def fetch_event_pages(self) -> list[EventPage]: ...

    def regionals_pages(self, pages: list[EventPage]) -> list[str]: ...

    def fetch_regionals(self, page_url: str) -> list[Regional]: ...
