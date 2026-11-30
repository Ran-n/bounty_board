#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 19:17:06.242788
Revised: 2026/11/21 19:17:23.864930

Use case: each player's automatic entry rules (``domain.auto_entry_rules``),
and arming the store events they match.

Rules are edited in place on the Players tab (``add``, ``save``, ``delete``)
or added from a store event ("Enter *name* here every Monday",
``add_habit``). After a rule changes and after every check, ``apply`` runs
on the automatic entries' thread: for each signed-in player with rules,
every tracked store event that matches one of them, isn't removed or
cancelled, opens for registration later, and the player isn't entered in,
armed for or disarmed from by hand, is armed through ``AutoEntries.arm``,
with the same check of the event as a click. Matches that clash (TCG+'s
two-hour slot) keep the more specific rule's, then the earlier. An event
that refuses arming (a questionnaire, entries at the store) is logged once
and not tried again while the app runs; one TCG+ couldn't be asked about is
tried again after ``RETRY_AFTER``.

Rules are kept when their player signs out; they arm nothing until the
player signs in again. A deleted or changed rule leaves the arms it made.
"""

import datetime as dt
import logging
from collections.abc import Callable
from dataclasses import dataclass, replace

from bounty_board.application.clock import Clock
from bounty_board.application.ports.settings import SecretVaultError, SettingsRepository
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.application.store_entries import StoreEntries
from bounty_board.application.store_events import distance_from, home_of
from bounty_board.domain.auto_entry_rules import (
    AutoEntryRule,
    Match,
    RuleScope,
    pick,
    rule_matches,
    specificity,
)
from bounty_board.domain.preferences import StoreEventSettings
from bounty_board.domain.store_entries import EntryResult, Questionnaire
from bounty_board.domain.store_event_kinds import alert_kind
from bounty_board.domain.store_events import StoreEvent

logger = logging.getLogger("bounty_board.application.auto_entry_rules")

RETRY_AFTER = dt.timedelta(minutes=10)
"""How long an event TCG+ couldn't be asked about waits before a rule tries to arm it again."""
FAILURES = (SourceError, SecretVaultError)

type Arm = Callable[[int, int], EntryResult | Questionnaire | None]
"""``AutoEntries.arm``: (player ID, event ID) → ``None`` once armed, else why not."""


class AutoEntryRules:
    def __init__(
        self,
        uow: UnitOfWorkFactory,
        entries: StoreEntries,
        arm: Arm,
        changed: Callable[[], None],
        settings: SettingsRepository,
        clock: Clock,
    ) -> None:
        """``changed`` is told after every change of a rule, so the rules are applied again soon."""
        self._uow = uow
        self._entries = entries
        self._arm = arm
        self._changed = changed
        self._settings = settings
        self._clock = clock
        self._refused: set[tuple[int, int]] = set()
        """(player, event) whose arming was refused: not tried again while the app runs."""
        self._failed: dict[tuple[int, int], dt.datetime] = {}
        """(player, event) TCG+ couldn't be asked about, and when."""

    # ------------------------------------------------------------- editing

    def all(self) -> list[AutoEntryRule]:
        with self._uow() as uow:
            return uow.auto_entry_rules.all()

    def stores(self) -> dict[int, str]:
        """Every store the app knows, by TCG+ organizer ID: what a rule can name."""
        with self._uow() as uow:
            return uow.store_events.store_names()

    def add(self, player_id: int) -> AutoEntryRule:
        """A new rule at the end of the player's: favourite stores, every day, no type yet (so it arms nothing)."""
        with self._uow() as uow:
            last = max((r.position for r in uow.auto_entry_rules.all() if r.player_id == player_id), default=-1)
            rule = uow.auto_entry_rules.save(AutoEntryRule(player_id, position=last + 1))
        logger.info("player %d: automatic entry rule %d added", player_id, rule.id)
        return rule

    def save(self, rule: AutoEntryRule) -> AutoEntryRule:
        """Store the rule as edited. Raises ``KeyError`` when it was deleted meanwhile."""
        with self._uow() as uow:
            saved = uow.auto_entry_rules.save(rule)
        logger.info(
            "player %d: automatic entry rule %d saved (%s, store %s, %d day(s), %d type(s))",
            rule.player_id,
            saved.id,
            rule.scope,
            rule.store_id,
            len(rule.weekdays),
            len(rule.kinds),
        )
        self._changed()
        return saved

    def delete(self, rule_id: int) -> None:
        with self._uow() as uow:
            uow.auto_entry_rules.delete(rule_id)
        logger.info("automatic entry rule %d deleted", rule_id)
        self._changed()

    def add_habit(self, player_id: int, e: StoreEvent) -> AutoEntryRule:
        """Enter the player at this event's store every week on its weekday and of its type: ticks them on the
        player's rule for that store, or adds one."""
        weekday, kind = e.starts_at.weekday(), alert_kind(e.kind)
        with self._uow() as uow:
            rules = [r for r in uow.auto_entry_rules.all() if r.player_id == player_id]
        own = next((r for r in rules if r.scope is RuleScope.STORE and r.store_id == e.store_id), None)
        if own is None:
            position = max((r.position for r in rules), default=-1) + 1
            days, kinds = frozenset({weekday}), frozenset({kind})
            rule = AutoEntryRule(player_id, RuleScope.STORE, e.store_id, days, kinds, position=position)
        else:
            rule = replace(own, weekdays=own.weekdays | {weekday}, kinds=own.kinds | {kind})
        return self.save(rule)

    # ------------------------------------------------------------- arming

    def apply(self) -> int:
        """Arm every event a signed-in player's rules match (see the module's docstring); how many were armed."""
        now, settings = self._clock(), self._settings.current
        with self._uow() as uow:
            rules = uow.auto_entry_rules.all()
            if not rules:
                return 0
            tracked = uow.store_events.tracked()
            skipped = uow.auto_entry_rules.skipped()
            armed = {(a.player_id, a.event_id) for a in uow.auto_entries.armed()}
        try:
            signed_in = set(self._entries.accounts())
        except SecretVaultError as ex:
            logger.error("automatic entry rules not applied: the TCG+ sessions are unreadable (%s)", ex)
            return 0
        events = [t.event for t in tracked if t.removed_at is None and not t.event.cancelled]
        origin = home_of(settings)
        world = _World(now, settings.stores, events, {e.id: distance_from(origin, e) for e in events}, armed | skipped)
        done = 0
        for player_id in sorted({r.player_id for r in rules} & signed_in):
            own = [r for r in rules if r.player_id == player_id and r.ready]
            taken = [e for e in events if (player_id, e.id) in armed or self._entries.entered(player_id, e.id)]
            matches = self._matches(player_id, own, taken, world)
            chosen = pick(matches, taken)
            for m in matches:
                if m.event not in chosen:
                    logger.info("player %d: TCG+ event %d not armed, it clashes with another", player_id, m.event.id)
            done += sum(self._try(player_id, e, now) for e in chosen)
        return done

    def _matches(self, player_id: int, own: list[AutoEntryRule], taken: list[StoreEvent], w: "_World") -> list[Match]:
        """The events the player's rules match that are still to arm, each with its most specific rule's rank."""
        found = []
        for e in w.events:
            key = (player_id, e.id)
            opens = e.registration_opens_at
            if key in w.left_alone or e in taken or opens is None or opens <= w.now or not self._askable(key, w.now):
                continue
            ranks = [specificity(r) for r in own if rule_matches(r, e, w.stores, w.distances[e.id])]
            if ranks:
                found.append(Match(e, min(ranks)))
        return found

    def _askable(self, key: tuple[int, int], now: dt.datetime) -> bool:
        failed = self._failed.get(key)
        return key not in self._refused and (failed is None or now - failed >= RETRY_AFTER)

    def _try(self, player_id: int, e: StoreEvent, now: dt.datetime) -> bool:
        """Arm the player for the event; whether it worked."""
        key = (player_id, e.id)
        try:
            result = self._arm(player_id, e.id)
        except FAILURES as ex:
            logger.warning("player %d: TCG+ event %d not armed by a rule: %s", player_id, e.id, ex)
            self._failed[key] = now
            return False
        self._failed.pop(key, None)
        if result is None:
            logger.info("player %d armed for TCG+ event %d by a rule", player_id, e.id)
            return True
        if isinstance(result, EntryResult) and result.outcome.entered:
            logger.info("player %d entered in TCG+ event %d by a rule (registration was open)", player_id, e.id)
            return True
        self._refused.add(key)
        why = result.outcome if isinstance(result, EntryResult) else "questionnaire"
        logger.info("player %d: TCG+ event %d matches a rule but can't be armed (%s)", player_id, e.id, why)
        return False


@dataclass(frozen=True, slots=True)
class _World:
    """What one ``apply`` reads once for every player."""

    now: dt.datetime
    stores: StoreEventSettings
    events: list[StoreEvent]
    distances: dict[int, float | None]
    left_alone: set[tuple[int, int]]
    """(player, event) already armed, or disarmed by hand."""
