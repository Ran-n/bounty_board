#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:24:52.670259
Revised: 2026/11/21 19:17:20.958110

The automatic entries' passes over the arms, one event at a time (run by
``AutoEntries``'s thread, ``bounty-board-auto-entry``):

- ``WARM_UP`` before the opening, the event is read again with each armed
  player's session (renewing it then, never at the opening second) and TCG+'s
  clock is measured from the answer's ``Date`` header. An event that changed
  meanwhile (cancelled, a questionnaire appeared, signed out) drops that
  player's arm and says why.
- At the opening by TCG+'s clock each armed player's entry is sent, one after
  another in the order armed: TCG+'s firewall answers bursts of write calls
  with a 403 that locks every player out. "Too early" answers are sent again a
  second later, at most ``FIRE_TRIES`` calls per player in all.
- One ``AUTO_ENTRY`` alert per event then says how it went for each player.

A missed opening (app closed, PC asleep) fires once, with no warm-up, if less
than ``LATE_LIMIT`` ago and the event hasn't started; the alert says it was
late. Older ones, and arms on events removed, cancelled or started, are
dropped with an alert saying why. Nothing fires while ``allowed`` says no (the
licence is locked): the arms wait. The opening time is read from the database
on every pass, so a store check that moves it moves the firing too.
"""

import datetime as dt
import logging
import threading
import time
from collections.abc import Callable, Sequence
from dataclasses import dataclass
from typing import Protocol

from bounty_board.application.clock import Clock
from bounty_board.application.entry_text import outcome_text, problem_text
from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.application.ports.store_entries import SignedOutError
from bounty_board.application.store_entries import StoreEntries
from bounty_board.domain import alerts
from bounty_board.domain.alerts import Alert
from bounty_board.domain.auto_entries import (
    FIRE_TRIES,
    MAX_SLEEP,
    RETRY_GAP,
    Armed,
    Drop,
    arm_refusal,
    clock_offset,
    fire_at,
    retry_worthy,
    stale,
    warm_up_at,
)
from bounty_board.domain.store_entries import EntryOutcome, EntryResult, entry_blocker
from bounty_board.domain.store_events import StoreEvent, TrackedStoreEvent
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.application.auto_entries")

FAILURES = (SignedOutError, SourceError, SecretVaultError)
"""What a TCG+ call fails with in words of its own; anything else is a bug (logged in full, reported too)."""
NO_OFFSET = dt.timedelta(0)
ENTERED_NOW = (EntryOutcome.REGISTERED, EntryOutcome.ALREADY_ENTERED)
"""Said "entered" in the alert: already entered at the opening means TCG+ has the entry either way."""

type Names = dict[int | None, str]
"""Each player's handle, by ID."""


class AlertSink(Protocol):
    def dispatch(self, alerts: list[Alert]) -> object: ...


@dataclass(frozen=True, slots=True)
class _Warm:
    """What the warm-up found for an event: its opening by TCG+, and TCG+'s clock minus the PC's."""

    opens_at: dt.datetime | None
    offset: dt.timedelta


class AutoEntryTimer:
    def __init__(
        self,
        uow: UnitOfWorkFactory,
        entries: StoreEntries,
        dispatcher: AlertSink,
        clock: Clock,
        allowed: Callable[[], bool],
        sleep: Callable[[float], bool],
        stopping: threading.Event,
    ) -> None:
        """``sleep`` waits between tries (seconds) and says whether the app is stopping meanwhile, as ``stopping``
        is set then."""
        self._uow = uow
        self._entries = entries
        self._dispatcher = dispatcher
        self._clock = clock
        self._allowed = allowed
        self._sleep = sleep
        self._stopping = stopping
        self._warm: dict[int, _Warm] = {}
        """Per event warmed up, what that found; one thread at a time runs the passes."""
        self.next_due: dt.datetime | None = None
        """After a pass: the earliest warm-up or entry still to come; ``None`` when nothing is armed."""

    def tick(self) -> tuple[dt.datetime, bool]:
        """One pass over every arm: warm up, fire or drop what is due. Returns when the next pass is due, and
        whether any arm went (fired or dropped)."""
        now = self._clock()
        with self._uow() as uow:
            arms = uow.auto_entries.armed()
            events = {s.event.id: s for s in uow.store_events.tracked()} if arms else {}
            names: Names = {p.id: p.handle for p in uow.players.all()} if arms else {}
        groups: dict[int, list[Armed]] = {}
        for a in arms:
            groups.setdefault(a.event_id, []).append(a)
        self._warm = {i: w for i, w in self._warm.items() if i in groups}
        dues, changed = [], False
        for event_id, group in groups.items():
            if self._stopping.is_set():
                break
            due, went = self._event_pass(events.get(event_id), group, names, now)
            dues += [due] if due is not None else []
            changed |= went
        self.next_due = min(dues, default=None)
        return min([now + MAX_SLEEP, *dues]), changed

    def _event_pass(
        self, tracked: TrackedStoreEvent | None, group: list[Armed], names: Names, now: dt.datetime
    ) -> tuple[dt.datetime | None, bool]:
        """Do what is due for one event's arms: (when its next step is due, whether any arm went)."""
        if tracked is None:  # gone from the database: its arms went with it, unless it went this very moment
            self._disarm(group)
            return None, True
        e = tracked.event
        left = self._not_entered(group)
        warm = self._warm.get(e.id)
        opens = warm.opens_at if warm is not None else e.registration_opens_at
        drop = _gone(tracked) or stale(opens, e.starts_at, now)
        if drop is not None or not left:
            if left and drop is not None:
                self._drop(e, left, names, drop)
            return None, True
        if not self._allowed():
            logger.debug("TCG+ event %d: not licensed; its arms wait", e.id)
            return None, len(left) != len(group)
        offset = warm.offset if warm is not None else NO_OFFSET
        if opens is None or now >= fire_at(opens, offset):
            self._fire(e, left, names, opens, late=warm is None)
            return None, True
        if warm is None and now >= warm_up_at(opens, offset):
            return now, self._warm_up(e, left, names, now) or len(left) != len(group)
        due = warm_up_at(opens, offset) if warm is None else fire_at(opens, offset)
        return due, len(left) != len(group)

    def _not_entered(self, group: list[Armed]) -> list[Armed]:
        """The arms whose player TCG+ doesn't list as entered yet; the others are disarmed (nothing left to do)."""
        entered = [a for a in group if self._entries.entered(a.player_id, a.event_id) is True]
        for a in entered:
            logger.info("player %d is entered in TCG+ event %d already; arm removed", a.player_id, a.event_id)
        self._disarm(entered)
        return [a for a in group if a not in entered]

    def _warm_up(self, e: StoreEvent, group: list[Armed], names: Names, now: dt.datetime) -> bool:
        """Read the event once more for each armed player and measure TCG+'s clock; whether any arm was dropped."""
        offset: dt.timedelta | None = None
        opens = e.registration_opens_at
        dropped: list[tuple[Armed, str]] = []
        for a in group:
            handle = _handle(names, a)
            try:
                conditions = self._entries.warm_up(a.player_id, e.id)
            except SignedOutError:
                dropped.append((a, t("entry.auto_signed_out", name=handle)))
                continue
            except FAILURES as ex:  # the opening may still work: the entry call reports it then
                logger.warning("warming up player %d for TCG+ event %d failed: %s", a.player_id, e.id, ex)
                continue
            measured = self._entries.server_clock()
            if offset is None and measured is not None:
                offset = clock_offset(*measured)
            if conditions.opens_at is not None and conditions.opens_at != opens:
                logger.info("TCG+ event %d opens at %s by TCG+, not %s as stored", e.id, conditions.opens_at, opens)
                opens = conditions.opens_at
            blocked = entry_blocker(conditions, now)
            refusal = None if blocked is None else arm_refusal(conditions, blocked)
            if refusal is not None:
                dropped.append((a, outcome_text(refusal, handle, e)))
        if offset is None:
            logger.warning("TCG+ event %d: TCG+ gave no clock; entering by the PC's clock", e.id)
        else:
            logger.info("TCG+ event %d warmed up: TCG+'s clock is %+d ms off the PC's", e.id, _ms(offset))
        self._warm[e.id] = _Warm(opens, offset or NO_OFFSET)
        if dropped:
            self._disarm([a for a, _ in dropped])
            self._alert(e, [line for _, line in dropped], [a.player_id for a, _ in dropped], late=False)
        return bool(dropped)

    def _fire(self, e: StoreEvent, group: list[Armed], names: Names, opens: dt.datetime | None, late: bool) -> None:
        """Send each armed player's entry, one after another; "too early" ones again a second later. Stopped
        meanwhile, the arms stay: they fire late next time, if still in time."""
        last: dict[int, EntryResult | Exception] = {}
        pending = list(group)
        for attempt in range(1, (1 if late else FIRE_TRIES) + 1):
            again = []
            for a in pending:
                if self._stopping.is_set():
                    return
                last[a.player_id] = result = self._send(a, attempt)
                since = self._clock() - (opens or self._clock())
                if isinstance(result, EntryResult) and retry_worthy(result.outcome, since):
                    again.append(a)
            pending = again
            if not pending or late or attempt == FIRE_TRIES:
                break
            if self._sleep(RETRY_GAP.total_seconds()):
                return
        self._disarm(group)
        lines = [_line(last[a.player_id], _handle(names, a), e) for a in group]
        self._alert(e, lines, [a.player_id for a in group], late)

    def _send(self, a: Armed, attempt: int) -> EntryResult | Exception:
        started = time.monotonic()
        try:
            result = self._entries.fire(a.player_id, a.event_id)
        except FAILURES as ex:
            logger.warning("automatic entry of player %d in TCG+ event %d failed: %s", a.player_id, a.event_id, ex)
            return ex
        except Exception as ex:  # reported in the alert as a bug; the next player still fires
            logger.exception("automatic entry of player %d in TCG+ event %d failed", a.player_id, a.event_id)
            return ex
        logger.info(
            "automatic entry: player %d, TCG+ event %d, try %d: %s %s (%d ms)",
            a.player_id,
            a.event_id,
            attempt,
            result.outcome,
            result.detail,
            round((time.monotonic() - started) * 1000),
        )
        return result

    def _drop(self, e: StoreEvent, group: list[Armed], names: Names, why: Drop) -> None:
        logger.info("TCG+ event %d: %d arm(s) dropped (%s)", e.id, len(group), why)
        self._disarm(group)
        lines = [t(f"entry.auto_dropped_{why}", name=_handle(names, a)) for a in group]
        self._alert(e, lines, [a.player_id for a in group], late=False)

    def _alert(self, e: StoreEvent, lines: Sequence[str], player_ids: Sequence[int], late: bool) -> None:
        try:
            self._dispatcher.dispatch([alerts.auto_entry(e, lines, player_ids, late)])
        except Exception:  # the entries are done either way; the alert's failure is logged in full
            logger.exception("sending the automatic entry alert for TCG+ event %d failed", e.id)

    def _disarm(self, group: Sequence[Armed]) -> None:
        if not group:
            return
        with self._uow() as uow:
            for a in group:
                uow.auto_entries.disarm(a.player_id, a.event_id)


def _gone(tracked: TrackedStoreEvent) -> Drop | None:
    if tracked.removed_at is not None:
        return Drop.REMOVED
    return Drop.CANCELLED if tracked.event.cancelled else None


def _handle(names: Names, a: Armed) -> str:
    return names.get(a.player_id) or f"#{a.player_id}"


def _line(result: EntryResult | Exception, handle: str, e: StoreEvent) -> str:
    """One player's line in the alert."""
    if isinstance(result, Exception):
        return problem_text(result, handle)
    if result.outcome in ENTERED_NOW:
        return t("entry.auto_entered", name=handle)
    if result.outcome is EntryOutcome.WAITLISTED:
        return t("entry.auto_waitlisted", name=handle)
    return outcome_text(result, handle, e)


def _ms(offset: dt.timedelta) -> int:
    return round(offset.total_seconds() * 1000)
