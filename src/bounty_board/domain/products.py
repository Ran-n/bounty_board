#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 14:40:35.240669
Revised: 2026/11/02 08:41:02.407010

Products: boosters, decks and other goods listed on the official site's
product page, with their release date and price.

The list gives no product ID. A product is known by its link and title
together, since one page can describe several products (the four starter
decks of one release share a page). A product whose title changed while its
link stayed the only one of its kind is the same product, renamed.

The list is paged and its order isn't stable between pages, so a product
missing from one read says nothing: products are never reported removed.
For the same reason a product seen for the first time isn't necessarily
news: one listed for years may simply have been skipped by every earlier
read. ``is_announcement`` tells the two apart.
"""

import datetime as dt
from collections import defaultdict
from collections.abc import Callable
from dataclasses import dataclass, field

from bounty_board.domain.diff import Diff, Match
from bounty_board.domain.events import FieldChange
from bounty_board.i18n import format_date, label

PRODUCT_CATEGORIES = ("boosters", "decks", "others")
"""The site's own category keys, in its display order."""
LISTED_SLACK = dt.timedelta(days=1)
"""How much earlier than the previous read a product may say it was put up and still be news (dates are whole days)."""


@dataclass(frozen=True, slots=True)
class Product:
    link: str
    title: str
    category: str
    """The site's category key (see ``PRODUCT_CATEGORIES``); kept as given when it is a new one."""
    release_date: dt.date | None
    """``None`` while the site gives none (made-to-order and announced products)."""
    price: str = ""
    """As published ("USD $4.99 per pack"); empty when the site gives none."""
    image: str = ""
    tags: tuple[str, ...] = ()
    """Where it is sold, as published ("PREMIUM BANDAI", "Official Shops Exclusive")."""
    listed_on: dt.date | None = field(default=None, compare=False)
    """The day the site put it up, when the list says (only as read; not stored)."""

    @property
    def key(self) -> tuple[str, str]:
        return self.link, self.title

    def is_upcoming(self, today: dt.date) -> bool:
        """Not out yet: released after ``today``, or no release date given."""
        return self.release_date is None or self.release_date > today


@dataclass(frozen=True, slots=True)
class ProductDetails:
    """What a product's own page adds to the list: read when the product is opened, never stored."""

    lead: tuple[str, ...] = ()
    """Description paragraphs, as published."""
    facts: tuple[tuple[str, str], ...] = ()
    """(label, value) pairs as published: ("Contents", "127+1 types in total"), ("Rarities", ...)."""
    notes: tuple[str, ...] = ()
    """The fine print ("*The illustration may differ somewhat from the final product.")."""
    pictures: tuple[str, ...] = ()
    """Every picture of the product on its page, in page order."""


@dataclass(frozen=True, slots=True)
class StoredProduct:
    id: int
    product: Product


@dataclass(frozen=True, slots=True)
class TrackedProduct:
    id: int
    product: Product
    first_seen: dt.datetime
    last_changed_at: dt.datetime | None
    announced: bool = False
    """It was news when first seen (see ``is_announcement``)."""


RELEASE_GRACE_DAYS = 3
"""A release day alert is still sent this many days late (the PC was off on the day)."""


def release_alert_due(release: dt.date, today: dt.date, seen: dt.date) -> bool:
    """Whether the release day alert of a product out on ``release`` is due ``today``.

    Due on the day and, as a catch-up, for ``RELEASE_GRACE_DAYS`` after it, but only for a product the app knew
    (``seen``: the day it was first listed) before it came out: one first read after the fact is no news.
    """
    return 0 <= (today - release).days <= RELEASE_GRACE_DAYS and seen <= release


def is_announcement(product: Product, previous_read: dt.date, today: dt.date) -> bool:
    """Whether a product seen for the first time, after an earlier read of the list, is news.

    It is when the site put it up since ``previous_read``; when the list doesn't say, when it isn't out yet.
    A product already out, or put up long before, was only missed by the earlier reads.
    """
    if product.listed_on is not None:
        return product.listed_on >= previous_read - LISTED_SLACK
    return product.release_date is None or product.release_date >= today


def category_label(category: str) -> str:
    """A category in the language in use ("boosters" → "Boosters"); a new one as the site names it."""
    return label("product_category", category)


PRODUCT_FIELDS: dict[str, Callable[[Product], str]] = {
    "title": lambda p: p.title,
    "category": lambda p: p.category,
    "release_date": lambda p: p.release_date.isoformat() if p.release_date else "",
    "price": lambda p: p.price,
}
"""Tracked fields and their stored form, the same in every language (``shown_value`` translates it)."""


def shown_value(name: str, stored: str) -> str:
    """A stored product field (see ``PRODUCT_FIELDS``) in the language in use; other values unchanged."""
    if name == "release_date" and stored:
        try:
            return format_date(dt.date.fromisoformat(stored), "date")
        except ValueError:
            return stored
    if name == "category" and stored:
        return category_label(stored)
    return stored


def product_changes(old: Product, new: Product) -> tuple[FieldChange, ...]:
    return tuple(
        FieldChange(name, shown(old), shown(new)) for name, shown in PRODUCT_FIELDS.items() if shown(old) != shown(new)
    )


def diff_products(stored: list[StoredProduct], fetched: list[Product]) -> Diff[int, Product]:
    """Compare by link and title; then a leftover that is alone on its link on both sides is a rename.

    Repeats of a product in ``fetched`` (the paged list can show one twice) count once. Nothing is
    ever ``removed`` (see the module notes).
    """
    by_key = {s.product.key: s for s in stored}
    result: Diff[int, Product] = Diff()
    matched_ids: set[int] = set()
    seen: set[tuple[str, str]] = set()
    leftovers: list[Product] = []
    for product in fetched:
        if product.key in seen:
            continue
        seen.add(product.key)
        old = by_key.get(product.key)
        if old is None:
            leftovers.append(product)
            continue
        matched_ids.add(old.id)
        result.matched.append(Match(old.id, product, product_changes(old.product, product), False))
    stored_on_link: defaultdict[str, list[StoredProduct]] = defaultdict(list)
    for s in stored:
        stored_on_link[s.product.link].append(s)
    fetched_on_link: defaultdict[str, int] = defaultdict(int)
    for link, _ in seen:
        fetched_on_link[link] += 1
    for product in leftovers:
        olds = stored_on_link[product.link]
        if len(olds) == 1 and fetched_on_link[product.link] == 1:
            result.matched.append(Match(olds[0].id, product, product_changes(olds[0].product, product), False))
        else:
            result.added.append(product)
    return result
