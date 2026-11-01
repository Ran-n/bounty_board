#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.313701
Revised: 2026/11/01 17:05:16.363892

Prize support listed on a tournament page. Every event on that page shares it.

The page lists the prize table first (placing → items), then pictures of the
prizes, each under a caption that mostly repeats an item's name
("Promotion Playmat -Regional 26-27 Champion"). ``pictures_for`` pairs them.

Pure data, no I/O.
"""

import re
from dataclasses import dataclass

from bounty_board.domain.events import FieldChange


@dataclass(frozen=True, slots=True)
class PrizeTier:
    """One placing on the prize table, e.g. "Top 8" with its items."""

    label: str
    items: tuple[str, ...]


type PrizeTable = tuple[PrizeTier, ...]
"""Tiers in the order the site lists them (participation first, champion last)."""


@dataclass(frozen=True, slots=True)
class PrizePicture:
    """Images the page shows under one caption (a prize, or a pack with its featured cards)."""

    caption: str
    urls: tuple[str, ...]


type PrizeGallery = tuple[PrizePicture, ...]

_COUNT = re.compile(r"\s*x\s*\d+\s*$", re.IGNORECASE)
_NOTE = re.compile(r"\*.*$")


def pictures_for(item: str, gallery: PrizeGallery) -> tuple[str, ...]:
    """Image URLs for one prize item ("Promotion Playmat -Regional 26-27 Champion- x1")."""
    wanted = _key(item)
    for picture in gallery:
        caption = _key(picture.caption)
        if caption and (wanted == caption or wanted.startswith(caption)):
            return picture.urls
    return ()


def unmatched(table: PrizeTable, gallery: PrizeGallery) -> PrizeGallery:
    """Pictures no prize item claims (e.g. a pack's contents), to show after the table."""
    items = [_key(item) for tier in table for item in tier.items]

    def claimed(picture: PrizePicture) -> bool:
        # an empty key ("*note" alone, a caption in another script) would prefix every item, as in pictures_for
        caption = _key(picture.caption)
        return bool(caption) and any(i == caption or i.startswith(caption) for i in items)

    return tuple(p for p in gallery if not claimed(p))


def _key(text: str) -> str:
    """Comparison form: no "x1" count, no "*note", letters and digits only, lower case."""
    return re.sub(r"[^0-9a-z]", "", _COUNT.sub("", _NOTE.sub("", text)).casefold())


PRIZES_FIELD = "prizes"
"""Change-history field name for a page's prize table."""


def prize_change(old: PrizeTable, new: PrizeTable) -> FieldChange | None:
    """The page's prize table as a recorded change, or ``None`` when nothing changed."""
    return None if old == new else FieldChange(PRIZES_FIELD, describe(old), describe(new))


def describe(table: PrizeTable) -> str:
    """One line, champion first: "Champion: Playmat, Sleeves | Top 8: Pack x2"."""
    return " | ".join(f"{tier.label}: {', '.join(tier.items)}" for tier in reversed(table))


def headline(table: PrizeTable) -> str:
    """Short summary for tight spaces: the champion's first item, else the last tier's."""
    for tier in reversed(table):
        if tier.items:
            return f"{tier.label}: {tier.items[0]}"
    return ""


def cover(table: PrizeTable, gallery: PrizeGallery) -> str:
    """The picture that best shows a page's prizes: the highest placing's first prize with one, else the
    gallery's first picture; ``""`` when the page has none."""
    for tier in reversed(table):
        for item in tier.items:
            urls = pictures_for(item, gallery)
            if urls:
                return urls[0]
    return next((p.urls[0] for p in gallery if p.urls), "")
