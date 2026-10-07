#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.187817
Revised: 2026/10/05 14:34:23.165176

Use case: entry prices for Regionals.

After each check, every upcoming Regional's ticket page is read and the most
likely entry price kept. Prices only come from ticket pages; the user can't
set one.
"""

import datetime as dt
import logging
import threading

from bounty_board.application.clock import Clock, local_date
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.application.ports.tickets import TicketPageError, TicketPages
from bounty_board.domain.dates import parse_date_range
from bounty_board.domain.pricing import TicketPrice, find_ticket_price
from bounty_board.domain.tracking import TrackedRegional

logger = logging.getLogger("bounty_board.application.ticket_prices")


class TicketPrices:
    def __init__(self, uow: UnitOfWorkFactory, pages: TicketPages, clock: Clock) -> None:
        self._uow = uow
        self._pages = pages
        self._clock = clock

    def refresh(self, stop: threading.Event) -> int:
        """Read the ticket page of every upcoming Regional; returns how many were read."""
        read = 0
        for t in self._due():
            if stop.is_set():
                logger.info("ticket price lookups interrupted after %d", read)
                break
            try:
                page = self._pages.read(t.regional.link)
            except TicketPageError:
                continue  # logged by the adapter; the next check tries again
            money = find_ticket_price(page.text, page.currency)
            with self._uow() as uow:
                uow.prices.put(t.id, TicketPrice(money, checked_at=self._clock()))
            read += 1
            logger.debug("ticket price for regional %d: %s", t.id, money.label() if money else "not shown")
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
