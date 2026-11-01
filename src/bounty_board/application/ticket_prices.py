#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.187817
Revised: 2026/11/01 17:05:15.671188

Use case: entry prices for Regionals.

After each check, every upcoming Regional's ticket page is read and the most
likely entry price kept. A few pages are read at once (``PAGES_AT_ONCE``),
each price stored as soon as its page is in. Prices only come from ticket
pages; the user can't set one.
"""

import datetime as dt
import logging
import threading

from bounty_board.application.clock import Clock, local_date
from bounty_board.application.fan_out import fan_out
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.application.ports.tickets import TicketPageError, TicketPages
from bounty_board.domain.dates import parse_date_range
from bounty_board.domain.pricing import TicketPrice, find_ticket_price
from bounty_board.domain.tracking import TrackedRegional

logger = logging.getLogger("bounty_board.application.ticket_prices")

PAGES_AT_ONCE = 4
"""Ticket pages are on several sellers' sites, some behind bot walls (Tixr's DataDome): a few at once, not a burst.
Pages read in the hidden page window still go one at a time (``PageWindow`` holds a lock)."""


class TicketPrices:
    def __init__(self, uow: UnitOfWorkFactory, pages: TicketPages, clock: Clock) -> None:
        self._uow = uow
        self._pages = pages
        self._clock = clock

    def refresh(self, stop: threading.Event) -> int:
        """Read the ticket page of every upcoming Regional; returns how many were read."""
        due = self._due()
        read = tried = 0
        for outcome in fan_out(due, lambda t: self._pages.read(t.regional.link), PAGES_AT_ONCE, "ticket-page", stop):
            tried += 1
            if isinstance(outcome.error, TicketPageError):
                continue  # logged by the adapter; the next check tries again
            t, page = outcome.item, outcome.result()
            money = find_ticket_price(page.text, page.currency)
            with self._uow() as uow:
                uow.prices.put(t.id, TicketPrice(money, checked_at=self._clock()))
            read += 1
            logger.debug("ticket price for regional %d: %s", t.id, money.label() if money else "not shown")
        if tried < len(due):  # fan_out ends early only when stopped
            logger.info("ticket price lookups interrupted after %d", read)
        if read:
            logger.info("read %d ticket page(s)", read)
        return read

    def _due(self) -> list[TrackedRegional]:
        today = local_date(self._clock())
        with self._uow() as uow:
            tracked = uow.events.regionals()
        return [t for t in tracked if _upcoming(t, today)]


def _upcoming(t: TrackedRegional, today: dt.date) -> bool:
    if t.removed_at is not None or not t.regional.link:
        return False
    span = parse_date_range(t.regional.date_text)
    return span is None or span.end >= today
