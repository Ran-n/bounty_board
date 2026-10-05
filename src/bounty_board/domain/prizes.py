#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.313701
Revised: 2026/10/05 11:14:47.889981

Prize support listed on a tournament page. Every event on that page shares it.

The page lists the prize table first (placing → items), then pictures of the
prizes, each under a caption that mostly repeats an item's name
("Promotion Playmat -Regional 26-27 Champion"). ``pictures_for`` pairs them.

Pure data, no I/O.
"""

import re
from dataclasses import dataclass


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
    return tuple(p for p in gallery if not any(i == _key(p.caption) or i.startswith(_key(p.caption)) for i in items))


def _key(text: str) -> str:
    """Comparison form: no "x1" count, no "*note", letters and digits only, lower case."""
    return re.sub(r"[^0-9a-z]", "", _COUNT.sub("", _NOTE.sub("", text)).casefold())


def headline(table: PrizeTable) -> str:
    """Short summary for tight spaces: the champion's first item, else the last tier's."""
    for tier in reversed(table):
        if tier.items:
            return f"{tier.label}: {tier.items[0]}"
    return ""
