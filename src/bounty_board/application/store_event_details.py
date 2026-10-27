#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 12:41:29.744802
Revised: 2026/10/19 12:45:13.373244

Use case: the full TCG+ page of a store event, read when the user opens it.

What was read is kept for ``FRESH_FOR``, so closing and reopening an event,
or seeing it on both the Stores and the Map tab, costs no new request,
while the number of players entered stays close to what TCG+ shows. Kept
in memory only: nothing here is tracked or alerted on.
"""

import dataclasses
import datetime as dt
import logging
import threading

from bounty_board.application.clock import Clock
from bounty_board.application.ports.store_events import StoreEventDetailSource
from bounty_board.domain.store_event_details import StoreEventDetails

logger = logging.getLogger("bounty_board.application.store_event_details")

FRESH_FOR = dt.timedelta(minutes=5)


class StoreEventPages:
    def __init__(self, source: StoreEventDetailSource, clock: Clock) -> None:
        self._source = source
        self._clock = clock
        self._read: dict[int, StoreEventDetails] = {}
        self._lock = threading.Lock()

    def read(self, event_id: int, fresh: bool = False) -> StoreEventDetails:
        """The event's page: the one read in the last ``FRESH_FOR`` (unless ``fresh``), else TCG+'s now.

        Raises ``SourceError`` when TCG+ can't be read; what was read before is kept.
        """
        known = self.last_read(event_id)
        if not fresh and known is not None and known.read_at is not None and self._clock() - known.read_at < FRESH_FOR:
            return known
        details = dataclasses.replace(self._source.details(event_id), read_at=self._clock())
        logger.info("read TCG+ event %d: %d entered", event_id, details.applicants)
        with self._lock:
            self._read[event_id] = details
        return details

    def last_read(self, event_id: int) -> StoreEventDetails | None:
        """What was last read for the event, however old; ``None`` when it never was."""
        with self._lock:
            return self._read.get(event_id)
