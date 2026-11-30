#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:24:52.287290
Revised: 2026/11/21 19:17:20.828260

Use case: enter armed players in a store event the moment its registration
opens on Bandai TCG+.

Clicking a player's "⏰" chip arms them (``arm``): the event's conditions are
read first, and an event the app couldn't enter them in at the opening (a
questionnaire to answer, entries taken at the store, a step only the TCG+
site does) is refused then, not at the opening. Arms live in the database,
so they survive a restart; the chips read them from memory (``armed``), kept
in step after every change.

A thread of its own (``bounty-board-auto-entry``) runs the passes over the
arms (``AutoEntryTimer``: warm-up, firing, dropping) when they are due, and
looks at the wall clock at least every ``MAX_SLEEP``, so a sleep of the PC
can't make it miss an opening.
"""

import datetime as dt
import logging
import threading
from collections.abc import Callable

from bounty_board.application.auto_entry_timer import AlertSink, AutoEntryTimer
from bounty_board.application.clock import Clock
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.application.store_entries import StoreEntries
from bounty_board.domain.auto_entries import MAX_SLEEP, WARM_UP, arm_refusal
from bounty_board.domain.store_entries import EntryResult, Questionnaire, entry_blocker

logger = logging.getLogger("bounty_board.application.auto_entries")

THREAD = "bounty-board-auto-entry"
RULES_QUIET = WARM_UP + dt.timedelta(minutes=1)
"""The rules aren't applied this close to an armed opening: their TCG+ calls must not hold up the entries."""


class AutoEntries:
    def __init__(
        self,
        uow: UnitOfWorkFactory,
        entries: StoreEntries,
        dispatcher: AlertSink,
        clock: Clock,
        allowed: Callable[[], bool] = lambda: True,
        sleep: Callable[[float], bool] | None = None,
    ) -> None:
        """``allowed`` says whether the app may work now (it is licensed). ``sleep`` waits between tries (seconds)
        and says whether the app is stopping meanwhile; the thread's stop by default."""
        self._uow = uow
        self._entries = entries
        self._clock = clock
        self._stop = threading.Event()
        self._wake = threading.Event()
        self._timer = AutoEntryTimer(uow, entries, dispatcher, clock, allowed, sleep or self._stop.wait, self._stop)
        self._thread: threading.Thread | None = None
        self._lock = threading.Lock()
        self._listeners: list[Callable[[], None]] = []
        self._rules: Callable[[], int] | None = None
        self._rules_due = threading.Event()
        self._rules_due.set()  # once at start: events listed while the app was closed
        self._armed: dict[int, frozenset[int]] = {}
        """Per event, the players armed: what the chips show, read without waiting on the database."""
        self._reload()  # here, before any view asks: the UI never waits on the database

    def armed(self, event_id: int) -> frozenset[int]:
        """The players armed for the event, as last read."""
        with self._lock:
            return self._armed.get(event_id, frozenset())

    def subscribe(self, listener: Callable[[], None]) -> None:
        """Called (from the timer's thread) after arms fired or were dropped."""
        with self._lock:
            self._listeners.append(listener)

    def arm(self, player_id: int, event_id: int) -> EntryResult | Questionnaire | None:
        """A click on a player's "⏰" chip: ``None`` once armed, else why not. When TCG+ says registration has
        opened already, the player is entered now instead (as a click on "+ name", questionnaire included).

        Raises ``SignedOutError`` / ``SourceError`` / ``SecretVaultError``."""
        conditions = self._entries.warm_up(player_id, event_id)
        blocked = entry_blocker(conditions, self._clock())
        if blocked is None:
            logger.info("player %d, TCG+ event %d: registration is open already; entering now", player_id, event_id)
            return self._entries.enter(player_id, event_id)
        refusal = arm_refusal(conditions, blocked)
        if refusal is not None:
            logger.info("player %d not armed for TCG+ event %d: %s", player_id, event_id, refusal.outcome)
            return refusal
        with self._uow() as uow:
            uow.auto_entries.arm(player_id, event_id, self._clock())
        logger.info("player %d armed for TCG+ event %d (opens %s)", player_id, event_id, conditions.opens_at)
        self._changed()
        return None

    def disarm(self, player_id: int, event_id: int) -> None:
        """A click on an armed chip: disarmed, and no rule arms the player for this event again."""
        with self._uow() as uow:
            uow.auto_entries.disarm(player_id, event_id)
            uow.auto_entry_rules.skip(player_id, event_id)
        logger.info("player %d disarmed for TCG+ event %d", player_id, event_id)
        self._changed()

    def follow_rules(self, apply: Callable[[], int]) -> None:
        """Arm what the players' rules match (``AutoEntryRules.apply``) on this thread whenever ``rules_due``."""
        self._rules = apply

    def rules_due(self) -> None:
        """A rule changed or a check ended: apply the rules on the next pass."""
        self._rules_due.set()
        self._wake.set()

    def tick(self) -> dt.datetime:
        """One pass over every arm (the thread's work, callable on its own); returns when the next is due."""
        next_at, changed = self._timer.tick()
        if changed:
            self._reload()
            self._tell()
        return next_at

    def start(self) -> None:
        self._stop.clear()
        self._thread = threading.Thread(target=self._loop, name=THREAD, daemon=True)
        self._thread.start()
        logger.info("auto entries started")

    def stop(self, timeout: float = 10.0) -> None:
        """Stop the timer and wait for it; an entry call in flight ends with the HTTP client's own timeout."""
        self._stop.set()
        self._wake.set()
        thread = self._thread
        if thread is not None and thread.is_alive():
            thread.join(timeout)
        if thread is not None and thread.is_alive():
            logger.error("thread %s did not stop within %.0fs", thread.name, timeout)
        else:
            logger.info("auto entries stopped")

    def _loop(self) -> None:
        while not self._stop.is_set():
            self._wake.clear()
            self._apply_rules()
            try:
                next_at = self.tick()
            except Exception:  # the next pass tries again: a bug in one pass must not end the timer
                logger.exception("an automatic entry pass failed")
                next_at = self._clock() + MAX_SLEEP
            wait = (next_at - self._clock()).total_seconds()
            self._wake.wait(min(max(wait, 0.0), MAX_SLEEP.total_seconds()))

    def _apply_rules(self) -> None:
        """Apply the rules when due, unless an armed opening is close (they wait until it's past)."""
        if self._rules is None or not self._rules_due.is_set():
            return
        due = self._timer.next_due
        if due is not None and due - self._clock() < RULES_QUIET:
            return
        self._rules_due.clear()
        try:
            armed = self._rules()
        except Exception:  # the next change or check tries again; the entries already armed still fire
            logger.exception("applying the automatic entry rules failed")
            return
        if armed:
            self._reload()
            self._tell()

    def _changed(self) -> None:
        """An arm was added or removed here: the chips and the timer's plan follow."""
        self._reload()
        self._wake.set()

    def _reload(self) -> None:
        with self._uow() as uow:
            arms = uow.auto_entries.armed()
        found: dict[int, set[int]] = {}
        for a in arms:
            found.setdefault(a.event_id, set()).add(a.player_id)
        with self._lock:
            self._armed = {i: frozenset(players) for i, players in found.items()}

    def _tell(self) -> None:
        with self._lock:
            listeners = list(self._listeners)
        for listener in listeners:
            try:
                listener()
            except Exception:  # one listener's bug must not stop the others hearing
                logger.exception("an automatic entry listener failed")
