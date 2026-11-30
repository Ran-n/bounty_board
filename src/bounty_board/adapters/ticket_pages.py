#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.060205
Revised: 2026/11/15 00:17:38.993334

``TicketPages`` over plain HTTP: downloads an organizer's registration page
and returns its visible text plus the currency the shop declares.

Shops that publish schema.org offers (Humanitix, Eventbrite) are read from
that data: each offer becomes a line "<name> Price: <amount> <currency>" in
front of the page text. An organizer page without offers that links to an
Eventbrite event (PPG's pages do) has up to ``MAX_FOLLOWED`` of those read too.

Pages that build their price with JavaScript (Weeztix, SangSang, Weezevent
widgets) yield no price. Shops behind a bot wall (Tixr uses DataDome) refuse
every scripted visitor on purpose; that is logged at INFO, not as a fault,
and the page is read again in the hidden ``browser`` window, which the wall
lets through. Without one, those Regionals get no price.
"""

import json
import logging
import re
from collections.abc import Iterator
from typing import Protocol

import httpx

from bounty_board.adapters import http_retry
from bounty_board.adapters.html_text import visible_text
from bounty_board.adapters.http_errors import one_line, safe_url
from bounty_board.adapters.http_identity import BROWSER_USER_AGENT
from bounty_board.adapters.page_window import PageWindowError
from bounty_board.application.ports.tickets import TicketPage, TicketPageError
from bounty_board.domain.pricing import page_currency

logger = logging.getLogger("bounty_board.adapters.ticket_pages")

TIMEOUT_S = 10.0
MAX_FOLLOWED = 2
_LINKED_TICKETS = re.compile(r"https?://(?:www\.)?eventbrite\.[a-z.]+/e/[\w-]+")
_STRUCTURED = re.compile(r"<script[^>]*application/ld\+json[^>]*>(.*?)</script>", re.S | re.I)
_OFFER_TYPES = {"Offer", "AggregateOffer"}
_BOT_WALL_HEADERS = {"x-datadome": "DataDome", "cf-mitigated": "Cloudflare"}


class Browser(Protocol):
    def read(self, url: str) -> str:
        """The page's HTML. Raises ``PageWindowError``."""
        ...


class HttpTicketPages:
    def __init__(self, client: httpx.Client, timeout_s: float = TIMEOUT_S, browser: Browser | None = None) -> None:
        self._client = client
        self._timeout = timeout_s
        self._browser = browser

    def read(self, url: str) -> TicketPage:
        page = self._get(url)
        offers, currency = offer_lines(page), page_currency(page)
        if not offers:
            for link in list(dict.fromkeys(_LINKED_TICKETS.findall(page)))[:MAX_FOLLOWED]:
                try:
                    linked = self._get(link)
                except TicketPageError:
                    continue  # logged in _get; the organizer page alone may still show a price
                offers += offer_lines(linked)
                currency = currency or page_currency(linked)
        return TicketPage(text="\n".join([*offers, visible_text(page)]), currency=currency)

    def _get(self, url: str) -> str:
        shown = safe_url(url)
        try:
            response = http_retry.send(
                self._client,
                "GET",
                url,
                headers={"User-Agent": BROWSER_USER_AGENT, "Accept-Language": "en"},
                timeout=self._timeout,
                follow_redirects=True,
            )
            response.raise_for_status()
        except (httpx.HTTPError, httpx.InvalidURL) as ex:  # InvalidURL: a scraped link httpx cannot parse
            reason = one_line(ex)
            wall = _bot_wall(ex)
            if not wall:
                logger.warning("ticket page %s unavailable: %s", shown, reason)
                raise TicketPageError(f"{shown}: {reason}") from ex
            logger.info("ticket page %s refuses scripted visitors (%s bot wall): %s", shown, wall, reason)
            browser = self._browser
            if browser is None:
                raise TicketPageError(f"{shown}: {reason}") from ex
            return self._in_browser(browser, url)
        return response.text

    def _in_browser(self, browser: Browser, url: str) -> str:
        shown = safe_url(url)
        try:
            return browser.read(url)
        except PageWindowError as ex:
            logger.warning("ticket page %s unavailable in the page window: %s", shown, ex)
            raise TicketPageError(f"{shown}: {ex}") from ex


def _bot_wall(ex: httpx.HTTPError | httpx.InvalidURL) -> str:
    """Name of the bot protection that refused the request, or ``""`` for an ordinary failure."""
    if not isinstance(ex, httpx.HTTPStatusError) or ex.response.status_code != 403:
        return ""
    return next((name for header, name in _BOT_WALL_HEADERS.items() if header in ex.response.headers), "")


def _types(kind: object) -> set[str]:
    """The schema.org types an ``@type`` names: one string, or a list of them (anything else names none)."""
    if isinstance(kind, str):
        return {kind}
    return {k for k in kind if isinstance(k, str)} if isinstance(kind, list) else set()


def offer_lines(page: str) -> list[str]:
    """One "<name> Price: <amount> <currency>" line per schema.org offer embedded in ``page``."""
    lines = []
    for block in _STRUCTURED.findall(page):
        try:
            found = list(_offers(json.loads(block), ""))
        except (ValueError, RecursionError):  # the latter: JSON nested deeper than Python can follow
            logger.debug("unreadable structured data block skipped")
            continue
        for name, offer in found:
            amount = offer.get("price", offer.get("lowPrice"))
            currency = offer.get("priceCurrency", "")
            if amount not in (None, "") and currency:
                lines.append(f"{offer.get('name') or name} Price: {amount} {currency}")
    return lines


def _offers(node: object, name: str) -> Iterator[tuple[str, dict]]:
    """Every offer in a JSON-LD tree, with the name of the nearest thing it is offered for."""
    if isinstance(node, list):
        for child in node:
            yield from _offers(child, name)
    elif isinstance(node, dict):
        if _OFFER_TYPES & _types(node.get("@type")):
            yield name, node
            return
        label = node.get("name")
        here = label if isinstance(label, str) else name
        for value in node.values():
            yield from _offers(value, here)
