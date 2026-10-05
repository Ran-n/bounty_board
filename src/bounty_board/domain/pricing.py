#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.249822
Revised: 2026/10/05 11:14:47.753942

Ticket prices: money values, and picking the Regional entry price out of a
ticket page's text.

Ticket pages belong to each organizer (Weezevent, RK9, Humanitix, their own
shop...), so there is no shared layout. ``find_ticket_price`` scores every
amount by the words just before and after it: Regional/entry/price words
count for it; side events, Treasure Cups, spectators, booking fees and
vouchers count against it. Free (0) amounts are ignored.
"""

import datetime as dt
import re
from collections import Counter
from dataclasses import dataclass

SYMBOLS = {"€": "EUR", "£": "GBP", "R$": "BRL", "CA$": "CAD", "A$": "AUD", "NZ$": "NZD", "MX$": "MXN", "US$": "USD"}
"""Unambiguous symbols. A bare ``$`` keeps ``$`` unless the page says which dollar."""

CODES = ("EUR", "GBP", "USD", "CAD", "AUD", "NZD", "MXN", "CLP", "BRL", "SEK", "DKK", "NOK", "CHF", "PLN", "CZK")
"""ISO codes recognised next to an amount."""

DOLLARS = frozenset({"USD", "CAD", "AUD", "NZD", "MXN", "CLP"})

DISPLAY = {"EUR": "€", "GBP": "£", "USD": "$", "CAD": "CA$", "AUD": "A$", "NZD": "NZ$", "MXN": "MX$", "BRL": "R$"}

_CODE = "|".join(CODES)
_SYMBOL = "|".join(re.escape(s) for s in sorted(SYMBOLS, key=len, reverse=True)) + r"|\$"
_NUMBER = r"\d{1,3}(?:[.,]\d{3})+(?:[.,]\d{1,2})?|\d+(?:[.,]\d{1,2})?"
_PRICE_WORDS = r"price|preis|precio|preço|prix|cost|entry fee|inscri[cç][aã]o|inscripci[oó]n"
_AMOUNT = re.compile(
    rf"(?P<pre>{_SYMBOL}|\b(?:{_CODE})\b)\s?(?P<a>{_NUMBER})(?:\s?(?P<post_code>{_CODE})\b)?"
    rf"|(?P<b>{_NUMBER})\s?(?P<post>€|\b(?:{_CODE}|kr)\b)(?!\s?\d)"  # "Day 2 €38": the € belongs to 38
    rf"|(?P<label>(?:{_PRICE_WORDS})\s*:)\s*(?P<c>{_NUMBER})",
    re.IGNORECASE,
)
_FOR = re.compile(r"regional|entry|admission|player|competitor|price|preis|precio|preço|cost", re.IGNORECASE)
_STRONG = re.compile(r"regional", re.IGNORECASE)
_AGAINST = re.compile(
    r"side event|treasure cup|spectator|visitor|voucher|extra grand battle|bundle|total|\+\s*$", re.IGNORECASE
)
_FEE_AFTER = re.compile(r"^\s*(?:\w{3}\s+)?(?:fee|booking|service)", re.IGNORECASE)
_PAGE_CURRENCY = re.compile(rf'"(?:currency|priceCurrency|currencyCode)"\s*:\s*"({_CODE})"')
BEFORE, AFTER = 120, 12


@dataclass(frozen=True, slots=True, order=True)
class Money:
    amount_minor: int
    """Amount in hundredths (cents), whatever the currency."""
    currency: str
    """ISO code, or ``$`` when the page never says which dollar."""

    def label(self) -> str:
        whole, cents = divmod(self.amount_minor, 100)
        number = f"{whole:,}" if cents == 0 else f"{whole:,}.{cents:02d}"
        symbol = DISPLAY.get(self.currency)
        if symbol:
            return f"{symbol}{number}"
        return f"${number}" if self.currency == "$" else f"{number} {self.currency}"


@dataclass(frozen=True, slots=True)
class TicketPrice:
    """What is known about one Regional's entry price."""

    money: Money | None
    """``None``: the ticket page was read but showed no price."""
    manual: bool
    """Typed by the user; automatic lookups never overwrite it."""
    checked_at: dt.datetime


def page_currency(html: str) -> str:
    """Currency a shop page declares in its embedded JSON (Wix, Shopify, schema.org), or ``""``."""
    found = _PAGE_CURRENCY.search(html)
    return found.group(1).upper() if found else ""


def find_ticket_price(text: str, currency_hint: str = "") -> Money | None:
    """The most likely Regional entry price in ``text`` (plain text of a ticket page).

    Highest score wins; ties go to the amount the page repeats most, then to the first one.
    """
    scored: list[tuple[int, Money]] = []
    for m in _AMOUNT.finditer(text):
        money = _money(m, currency_hint)
        if money is None or money.amount_minor == 0:
            continue
        score = _score(text[max(0, m.start() - BEFORE) : m.start()], text[m.end() : m.end() + AFTER])
        if m.group("label"):
            score += 2  # "Price: 38" names itself as a price
        if score >= 0:
            scored.append((score, money))
    if not scored:
        return None
    counts = Counter(money for _, money in scored)
    order = {money: -i for i, (_, money) in reversed(list(enumerate(scored)))}
    return max(scored, key=lambda pair: (pair[0], counts[pair[1]], order[pair[1]]))[1]


def parse_price_input(text: str, default_currency: str) -> Money | None:
    """A price the user typed ("38", "€38,50", "45 USD"); ``None`` when it isn't one."""
    cleaned = text.strip()
    if not cleaned:
        return None
    m = _AMOUNT.fullmatch(cleaned)
    if m is not None:
        return _money(m, default_currency)
    bare = re.fullmatch(_NUMBER, cleaned)
    if bare is None:
        return None
    return Money(_minor(cleaned), default_currency or "$")


def _score(before: str, after: str) -> int:
    if _FEE_AFTER.match(after):
        return -1
    score = 0
    if _STRONG.search(before):
        score += 3
    if _FOR.search(before):
        score += 2
    if _AGAINST.search(before):
        score -= 5
    return score


def _money(m: re.Match[str], currency_hint: str) -> Money | None:
    number = m.group("a") or m.group("b") or m.group("c")
    if number is None:
        return None
    marker = (m.group("post_code") or m.group("pre") or m.group("post") or "").upper()
    currency = SYMBOLS.get(marker) or (marker if marker in CODES else "")
    if marker == "KR":
        currency = currency_hint if currency_hint in {"SEK", "DKK", "NOK"} else "SEK"
    if marker == "$":
        currency = currency_hint if currency_hint in DOLLARS else "$"
    elif not currency:
        currency = currency_hint
    if not currency:
        return None
    return Money(_minor(number), currency)


def _minor(number: str) -> int:
    """Hundredths from "1.234,56", "1,234.56", "38,00", "25.000" (thousands), "38"."""
    digits = number
    last_sep = max(digits.rfind(","), digits.rfind("."))
    if last_sep >= 0 and len(digits) - last_sep - 1 in (1, 2):
        whole, frac = digits[:last_sep], digits[last_sep + 1 :].ljust(2, "0")
    else:
        whole, frac = digits, "00"
    return int(re.sub(r"[.,]", "", whole) or "0") * 100 + int(frac)
