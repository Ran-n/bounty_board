#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.123412
Revised: 2026/10/06 11:02:52.715453

Port: reading an organizer's ticket page (the Regional's registration link).
"""

from dataclasses import dataclass
from typing import Protocol


class TicketPageError(Exception):
    """The ticket page could not be downloaded."""


@dataclass(frozen=True, slots=True)
class TicketPage:
    text: str
    """Visible text, one line per block."""
    currency: str = ""
    """Currency the shop declares in its page data, or ``""``."""


class TicketPages(Protocol):
    def read(self, url: str) -> TicketPage: ...
