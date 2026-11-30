#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 19:17:05.375311
Revised: 2026/11/21 19:17:23.713131

A player's automatic entry rules: which store events arm them by themselves.

A rule is a place (one store, the favourite stores, or within the alert
radius), weekdays and event types; an event matches when it is at that
place, on one of those days and of one of those types. Days are the event's
own, in the store's time zone (``StoreEvent.starts_at`` is in it), never the
PC's. Types are kept as types, never as a series, so a new season of a
type ("CS27-28 Store Championship …") matches the same rule with nothing to
do; a type the app doesn't know yet counts as "Other", as for alerts.

TCG+ takes one entry per two-hour slot: when two matches clash, the one from
the more specific rule wins (one store, then favourites, then the radius),
then the earlier start.
"""

from collections.abc import Iterable
from dataclasses import dataclass
from enum import StrEnum

from bounty_board.domain.preferences import StoreEventSettings
from bounty_board.domain.store_entries import CLASH_WINDOW
from bounty_board.domain.store_event_kinds import alert_kind
from bounty_board.domain.store_events import StoreEvent

ALL_DAYS = frozenset(range(7))
"""Monday (0) to Sunday (6), as ``datetime.weekday`` counts them."""


class RuleScope(StrEnum):
    STORE = "store"
    FAVOURITES = "favourites"
    RADIUS = "radius"


SPECIFICITY = {RuleScope.STORE: 0, RuleScope.FAVOURITES: 1, RuleScope.RADIUS: 2}
"""Which rule's match wins a clash: the lower, the more specific."""


@dataclass(frozen=True, slots=True)
class AutoEntryRule:
    player_id: int
    scope: RuleScope = RuleScope.FAVOURITES
    store_id: int | None = None
    """Only with ``RuleScope.STORE``."""
    weekdays: frozenset[int] = ALL_DAYS
    kinds: frozenset[str] = frozenset()
    """Event types as the alert settings list them (``ALL_STORE_EVENT_KINDS``)."""
    id: int | None = None
    position: int = 0
    """Order on the player's card."""

    @property
    def ready(self) -> bool:
        """Whether it can match anything: at least one day and one type ticked, and a store when it names one."""
        return bool(self.weekdays) and bool(self.kinds) and (self.scope is not RuleScope.STORE or bool(self.store_id))


def rule_matches(rule: AutoEntryRule, e: StoreEvent, stores: StoreEventSettings, distance_km: float | None) -> bool:
    if not rule.ready or e.starts_at.weekday() not in rule.weekdays or alert_kind(e.kind) not in rule.kinds:
        return False
    if rule.scope is RuleScope.STORE:
        return e.store_id == rule.store_id
    if rule.scope is RuleScope.FAVOURITES:
        return e.store_id in stores.favourite_stores
    return stores.near_enough(e.store_id, distance_km)


def specificity(rule: AutoEntryRule) -> int:
    return SPECIFICITY[rule.scope]


def clashes(e: StoreEvent, others: Iterable[StoreEvent]) -> bool:
    """Whether ``e`` starts within TCG+'s two-hour slot of any of ``others`` (itself excepted)."""
    return any(o.id != e.id and abs(o.starts_at - e.starts_at) <= CLASH_WINDOW for o in others)


@dataclass(frozen=True, slots=True)
class Match:
    """A store event a player's rule matches, with how specific that rule is."""

    event: StoreEvent
    rank: int


def pick(matches: Iterable[Match], taken: Iterable[StoreEvent]) -> list[StoreEvent]:
    """The matches to arm: the most specific first, then the earliest, each kept only when it doesn't clash with
    one kept before it or with ``taken`` (events the player is armed for or entered in already)."""
    kept: list[StoreEvent] = []
    busy = list(taken)
    for m in sorted(matches, key=lambda m: (m.rank, m.event.starts_at, m.event.id)):
        if not clashes(m.event, busy):
            kept.append(m.event)
            busy.append(m.event)
    return kept
