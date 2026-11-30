#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.529346
Revised: 2026/11/15 02:47:41.242380

Text formatting for the UI. Pure functions, no Flet.
"""

import datetime as dt
import re
from collections.abc import Iterable, Mapping
from urllib.parse import quote

from bounty_board.application.player_alerts import DELIVERY_ARROW, RECIPIENT_SEPARATOR
from bounty_board.domain.players import Player
from bounty_board.domain.pricing import TicketPrice
from bounty_board.i18n import decimal, format_date, label, t


def listed(items: Iterable[str]) -> str:
    """``items`` as one list within a sentence, with the language's own separator (", ", "、")."""
    return t("common.list_separator").join(items)


def listed_and(items: list[str]) -> str:
    """``items`` as a list ending in the language's "and": "A, B and C" (``common.joined_last`` joins the last)."""
    if len(items) < 2:
        return "".join(items)
    return t("common.joined_last", head=listed(items[:-1]), last=items[-1])


def countdown(days: int | None) -> str | None:
    """Badge text for an upcoming event: TODAY / TOMORROW / in Nd; ``None`` when past or undated."""
    if days is None or days < 0:
        return None
    if days == 0:
        return t("badge.today")
    if days == 1:
        return t("badge.tomorrow")
    return t("badge.in_days", days=days)


def relative_time(then: dt.datetime, now: dt.datetime) -> str:
    seconds = int((now - then).total_seconds())
    if seconds < 60:
        return t("time.just_now")
    if seconds < 3600:
        return t("time.minutes_ago", count=seconds // 60)
    if seconds < 86400:
        return t("time.hours_ago", count=seconds // 3600)
    days = seconds // 86400
    return t("time.days_ago", count=days) if days < 30 else format_date(then.astimezone(), "date")


def shorten(text: str, limit: int) -> str:
    """``text`` cut at a word boundary within ``limit`` characters and closed with an ellipsis; whole when short."""
    if len(text) <= limit:
        return text
    cut = text[: limit - 1]
    # a cut right after a word stays; else back to the last word's end (one long word has none to cut at)
    words = cut if text[limit - 1].isspace() else cut.rpartition(" ")[0] or cut
    return words.rstrip(" ,;:.-") + "…"


def remembered(ids: Iterable[int], existing: Iterable[int] | None) -> list[int]:
    """The IDs of open cards worth saving, sorted: those that still exist. While ``existing`` is ``None`` (the
    tab has not read its data yet) every one is kept, so a tab never opened this run does not lose them."""
    keep = set(ids) if existing is None else set(ids) & set(existing)
    return sorted(keep)


PLAYER_TOKEN = re.compile(r"#(\d+)")


def player_names(players: Iterable[Player]) -> dict[int, str]:
    """Player ID -> the name shown for them, for ``channel_label``."""
    return {p.stored_id: p.handle for p in players}


def channel_label(channel: str, names: Mapping[int, str] | None = None) -> str:
    """A delivery channel in words ("email" -> "Email").

    A player's delivery lists the players by ID only ("email → #3, #4": names never reach the log or the
    database), so each ``#id`` is shown as that player's name from ``names``, or as "player #3" when they are
    unknown or gone. Rows saved by older versions ("email → ana #3") keep their text as it was.
    """
    head, arrow, rest = channel.partition(DELIVERY_ARROW)
    recipients = RECIPIENT_SEPARATOR.join(_recipient(piece, names or {}) for piece in rest.split(RECIPIENT_SEPARATOR))
    return label("channel", head) + arrow + recipients


def _recipient(piece: str, names: Mapping[int, str]) -> str:
    token = PLAYER_TOKEN.fullmatch(piece)
    if token is None:
        return piece
    player_id = int(token[1])
    return names.get(player_id) or t("alerts.player_number", id=player_id)


def local_stamp(moment: dt.datetime) -> str:
    return format_date(moment.astimezone(), "stamp")


def distance_label(km: float | None) -> str | None:
    if km is None:
        return None
    return t("unit.km", value=decimal(km, 0 if km >= 10 else 1))


def parse_keywords(text: str) -> list[str]:
    seen, out = set(), []
    for part in text.split(","):
        word = part.strip()
        if word and word.casefold() not in seen:
            seen.add(word.casefold())
            out.append(word)
    return out


def parse_bounded_int(text: str, low: int, high: int) -> int | None:
    """Integer within ``[low, high]``, or ``None`` when ``text`` isn't one."""
    try:
        value = int(text.strip())
    except ValueError:
        return None
    return value if low <= value <= high else None


def price_label(price: TicketPrice | None) -> str | None:
    """Badge text for an entry price; ``None`` when none is known."""
    if price is None or price.money is None:
        return None
    return price.money.label()


def price_note(price: TicketPrice | None) -> str:
    """Where a price came from, for the badge tooltip."""
    if price is None:
        return t("price.not_read")
    if price.money is None:
        return t("price.none", checked=local_stamp(price.checked_at))
    return t("price.found", checked=local_stamp(price.checked_at))


def maps_link(place: str) -> str:
    """Google Maps search for ``place`` (directions live there, not in the app)."""
    return "https://www.google.com/maps/search/?api=1&query=" + quote(place)
