#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.168434
Revised: 2026/11/02 08:41:01.969055

Change detection between what is stored and what was just scraped.

Regionals have no ID on the site, so identity is inferred in tiers, per page:

1. same organizer + date + venue: the same event;
2. same organizer + venue: the date moved;
3. same organizer + date: the venue moved.

A removed event is not paired by tier 2 with a scraped one that starts after it ended: that is the next edition
(last year's event at the same venue), reported as new, not as the old one coming back with a new date.

Whatever is left over is new (scraped side) or removed (stored side). A stored
event that was marked removed and matches again is reported as restored.
"""

from collections.abc import Callable, Hashable, Iterable
from dataclasses import dataclass, field

from bounty_board.domain.dates import parse_date_range
from bounty_board.domain.events import PAGE_FIELDS, REGIONAL_FIELDS, EventPage, FieldChange, Regional, normalize


@dataclass(frozen=True, slots=True)
class StoredRegional:
    id: int
    regional: Regional
    removed: bool = False


@dataclass(frozen=True, slots=True)
class StoredPage:
    page: EventPage
    removed: bool = False


@dataclass(frozen=True, slots=True)
class Match[K, V]:
    key: K
    value: V
    changes: tuple[FieldChange, ...]
    restored: bool


@dataclass(slots=True)
class Diff[K, V]:
    added: list[V] = field(default_factory=list)
    matched: list[Match[K, V]] = field(default_factory=list)
    removed: list[K] = field(default_factory=list)

    @property
    def changed(self) -> list[Match[K, V]]:
        return [m for m in self.matched if m.changes]

    @property
    def restored(self) -> list[Match[K, V]]:
        return [m for m in self.matched if m.restored]


def field_changes(old: object, new: object, fields: Iterable[str]) -> tuple[FieldChange, ...]:
    return tuple(
        FieldChange(name, getattr(old, name), getattr(new, name))
        for name in fields
        if getattr(old, name) != getattr(new, name)
    )


def diff_regionals(stored: list[StoredRegional], scraped: list[Regional]) -> Diff[int, Regional]:
    result: Diff[int, Regional] = Diff()
    stored_pool, scraped_pool = list(stored), list(scraped)
    tiers: list[Callable[[Regional], Hashable]] = [
        lambda r: (normalize(r.organizer), normalize(r.date_text), normalize(r.venue)),
        lambda r: (normalize(r.organizer), normalize(r.venue)),
        lambda r: (normalize(r.organizer), normalize(r.date_text)),
    ]
    for key, compatible in zip(tiers, (None, _not_previous_edition, None), strict=True):
        for old, new in _pair(stored_pool, scraped_pool, lambda s, k=key: k(s.regional), key, compatible):
            changes = field_changes(old.regional, new, REGIONAL_FIELDS)
            result.matched.append(Match(old.id, new, changes, old.removed))
    result.added = scraped_pool
    result.removed = [s.id for s in stored_pool if not s.removed]
    return result


def diff_pages(stored: dict[str, StoredPage], scraped: dict[str, EventPage]) -> Diff[str, EventPage]:
    result: Diff[str, EventPage] = Diff()
    for url, page in scraped.items():
        old = stored.get(url)
        if old is None:
            result.added.append(page)
        else:
            result.matched.append(Match(url, page, field_changes(old.page, page, PAGE_FIELDS), old.removed))
    result.removed = [url for url, s in stored.items() if url not in scraped and not s.removed]
    return result


def _not_previous_edition(old: StoredRegional, new: Regional) -> bool:
    """False when ``old`` is a removed event whose dates were over before ``new`` starts; unreadable dates pair."""
    if not old.removed:
        return True
    was, now = parse_date_range(old.regional.date_text), parse_date_range(new.date_text)
    return was is None or now is None or now.start <= was.end


def _pair[A, B](
    left: list[A],
    right: list[B],
    left_key: Callable[[A], Hashable],
    right_key: Callable[[B], Hashable],
    compatible: Callable[[A, B], bool] | None = None,
) -> list[tuple[A, B]]:
    """Pair items one-to-one by key (and ``compatible``, when given), removing paired items from both lists in place."""
    buckets: dict[Hashable, list[A]] = {}
    for item in left:
        buckets.setdefault(left_key(item), []).append(item)
    pairs, unpaired_right = [], []
    for item in right:
        candidates = buckets.get(right_key(item), [])
        at = next((i for i, c in enumerate(candidates) if compatible is None or compatible(c, item)), None)
        if at is not None:
            pairs.append((candidates.pop(at), item))
        else:
            unpaired_right.append(item)
    paired_left = {id(a) for a, _ in pairs}
    left[:] = [a for a in left if id(a) not in paired_left]
    right[:] = unpaired_right
    return pairs
