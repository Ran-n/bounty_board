#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.187817
Revised: 2026/10/05 11:14:47.474231

Use case: entry prices for Regionals.

After each check, every upcoming Regional's ticket page is read and the most
likely entry price kept. A price the user types wins: automatic lookups never
overwrite it, and clearing it hands the Regional back to automatic lookups.
"""

import datetime as dt
import logging
import threading

from bounty_board.application.clock import Clock, local_date
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.application.ports.tickets import TicketPageError, TicketPages
from bounty_board.domain.dates import parse_date_range
from bounty_board.domain.pricing import TicketPrice, find_ticket_price, parse_price_input
from bounty_board.domain.tracking import TrackedRegional

logger = logging.getLogger("bounty_board.application.ticket_prices")

REGION_CURRENCY = {"Europe": "EUR", "North America": "USD", "Oceania": "AUD"}
"""Currency assumed for a typed price with no symbol, when the Regional has no price yet."""


class InvalidPrice(ValueError):
    """Typed text is not a price."""


class TicketPrices:
    def __init__(self, uow: UnitOfWorkFactory, pages: TicketPages, clock: Clock) -> None:
        self._uow = uow
        self._pages = pages
        self._clock = clock

    def refresh(self, stop: threading.Event) -> int:
        """Read the ticket page of every upcoming Regional without a typed price; returns how many were read."""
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
                current = uow.prices.all().get(t.id)
                if current is not None and current.manual:
                    continue  # typed while this page was loading
                uow.prices.put(t.id, TicketPrice(money, manual=False, checked_at=self._clock()))
            read += 1
            logger.debug("ticket price for regional %d: %s", t.id, money.label() if money else "not shown")
        if read:
            logger.info("read %d ticket page(s)", read)
        return read

    def set_manual(self, regional_id: int, text: str) -> TicketPrice | None:
        """Save a typed price; empty text removes it. Raises ``InvalidPrice`` when ``text`` isn't a price."""
        with self._uow() as uow:
            if not text.strip():
                uow.prices.clear(regional_id)
                logger.info("typed price for regional %d cleared", regional_id)
                return None
            known = uow.prices.all().get(regional_id)
            region = next((t.regional.region for t in uow.events.regionals() if t.id == regional_id), "")
            fallback = known.money.currency if known and known.money else REGION_CURRENCY.get(region, "")
            money = parse_price_input(text, fallback)
            if money is None:
                raise InvalidPrice(f"Not a price: {text!r}. Try 38, €38 or 45 USD.")
            price = TicketPrice(money, manual=True, checked_at=self._clock())
            uow.prices.put(regional_id, price)
        logger.info("typed price for regional %d: %s", regional_id, money.label())
        return price

    def _due(self) -> list[TrackedRegional]:
        today = local_date(self._clock())
        with self._uow() as uow:
            tracked, prices = uow.events.regionals(), uow.prices.all()
        return [t for t in tracked if _upcoming(t, today) and not (t.id in prices and prices[t.id].manual)]


def _upcoming(t: TrackedRegional, today: dt.date) -> bool:
    if t.removed_at is not None or not t.regional.link:
        return False
    span = parse_date_range(t.regional.date_text)
    return span is None or span.end >= today
