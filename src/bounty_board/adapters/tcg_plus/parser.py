#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.039214
Revised: 2026/11/11 17:09:34.072392

Bandai TCG+ event list JSON → ``StoreEvent``.

``GET api.bandai-tcg-plus.com/api/user/event/list`` answers
``{"success": {"event_list": [...], "total": N}}``. Each event carries:

- ``start_datetime`` as local wall time plus ``timezone`` (an IANA name);
- ``apply_start_datetime`` / ``event_created_at`` with a UTC offset;
- ``event_place_geo`` ``{"x": latitude, "y": longitude}`` (``place_geo`` as fallback);
- ``entryFee`` "7.000" with ``entry_fee_currency_code`` ("eur", "EUR" or "€");
- ``is_arriving_first`` false for lottery entry; ``is_capacity_hidden``.

Online events have no venue and are skipped. An event this parser can't
read (or an item that isn't an event at all) is skipped with a warning, so one odd entry doesn't lose the rest.
"""

import datetime as dt
import logging
import re
from decimal import Decimal
from typing import Any
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError

from bounty_board.domain.geo import Coordinates
from bounty_board.domain.pricing import SYMBOLS, Money
from bounty_board.domain.store_events import StoreEvent

logger = logging.getLogger("bounty_board.adapters.tcg_plus.parser")


class ResponseError(ValueError):
    """The response doesn't have the expected shape."""


def parse_event_list(payload: Any) -> tuple[list[StoreEvent], int]:
    """Events on one page of results, and how many results there are in total."""
    try:
        body = payload["success"]
        raw_events, total = body["event_list"], int(body.get("total") or 0)
    except (KeyError, TypeError, ValueError) as ex:
        raise ResponseError(f"unexpected event list response: {ex!r}") from ex
    if not isinstance(raw_events, list):
        raise ResponseError("event_list is not a list")
    events = []
    for raw in raw_events:
        try:
            event = parse_event(raw)
        except (KeyError, TypeError, ValueError, AttributeError, OverflowError, ZoneInfoNotFoundError) as ex:
            logger.warning("skipped unreadable TCG+ event %s: %r", _id_of(raw), ex)
            continue
        if event is not None:
            events.append(event)
    return events, total


def parse_event(raw: dict[str, Any]) -> StoreEvent | None:
    """One event; ``None`` for online events (no venue)."""
    if str(raw.get("online_flag", "0")) == "1":
        return None
    zone = ZoneInfo(raw["timezone"])
    return StoreEvent(
        id=int(raw["id"]),
        store_id=int(raw["organizer_id"]),
        store_name=clean_text(raw.get("organizer_name")),
        series=clean_text(raw.get("event_series_title")),
        starts_at=dt.datetime.fromisoformat(raw["start_datetime"]).replace(tzinfo=zone),
        address=_address(raw),
        coordinates=_coordinates(raw.get("event_place_geo")) or _coordinates(raw.get("place_geo")),
        entry_fee=_fee(raw.get("entryFee"), raw.get("entry_fee_currency_code")),
        capacity=None if raw.get("is_capacity_hidden") else _positive(raw.get("max_join_count")),
        lottery=raw.get("is_arriving_first") is False,
        registration_opens_at=moment(raw.get("apply_start_datetime")),
        cancelled=bool(raw.get("is_canceled")),
        store_link=clean_text(raw.get("organizer_url")) or clean_text(raw.get("organizer_sns_url")),
        listed_at=moment(raw.get("event_created_at")),
    )


def _id_of(raw: Any) -> str:
    return str(raw.get("id")) if isinstance(raw, dict) else "?"


def clean_text(value: Any) -> str:
    """The value as one line of text, runs of whitespace collapsed; "" for nothing."""
    return " ".join(str(value).split()) if value else ""


def _address(raw: dict[str, Any]) -> str:
    town = " ".join(p for p in (clean_text(raw.get("postcode")), clean_text(raw.get("city_code"))) if p)
    return ", ".join(p for p in (clean_text(raw.get("street_address")), town) if p)


def _coordinates(geo: Any) -> Coordinates | None:
    if not isinstance(geo, dict):
        return None
    try:
        latitude, longitude = float(geo["x"]), float(geo["y"])
    except (KeyError, TypeError, ValueError):
        return None
    if not (-90 <= latitude <= 90 and -180 <= longitude <= 180) or (latitude == 0 and longitude == 0):
        return None
    return Coordinates(latitude, longitude)


def _fee(amount: Any, currency: Any) -> Money | None:
    code = _currency(clean_text(currency))
    if amount in (None, "") or not code:
        return None
    try:
        minor = int((Decimal(str(amount)) * 100).to_integral_value())
    except (ArithmeticError, ValueError):  # "Infinity" (OverflowError), "NaN", numbers too large for a Decimal
        return None
    return Money(minor, code) if minor >= 0 else None


def _currency(text: str) -> str:
    return SYMBOLS.get(text, text.upper())


def _positive(value: Any) -> int | None:
    try:
        number = int(value)
    except (TypeError, ValueError):
        return None
    return number if number > 0 else None


def moment(value: Any) -> dt.datetime | None:
    """An ISO date-time (UTC when it has no offset); None for nothing. Raises ValueError when unreadable."""
    if not value:
        return None
    parsed = dt.datetime.fromisoformat(str(value))
    return parsed if parsed.tzinfo is not None else parsed.replace(tzinfo=dt.UTC)


def key_words(key: str) -> str:
    """A TCG+ key in words: ``alreadyApplied`` / ``already_applied`` → "already applied"."""
    return re.sub(r"(?<=[a-z])(?=[A-Z])", " ", key).replace("_", " ").lower()


def whole_number(value: Any) -> int:
    """The value as a whole number; 0 for nothing or anything unreadable."""
    try:
        return int(value)
    except (TypeError, ValueError):
        return 0
