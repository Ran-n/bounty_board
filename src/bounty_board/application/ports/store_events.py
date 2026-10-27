#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:25.683170
Revised: 2026/10/19 12:41:14.691088

Port: where store events come from (Bandai TCG+), and the full page of one.
"""

import datetime as dt
from typing import Protocol

from bounty_board.domain.geo import Coordinates
from bounty_board.domain.store_event_details import StoreEventDetails
from bounty_board.domain.store_events import StoreListing


class StoreEventSource(Protocol):
    def search(self, centre: Coordinates, radius_km: int, first_day: dt.date, last_day: dt.date) -> StoreListing:
        """Store events within ``radius_km`` of ``centre`` starting between the two days.

        Raises ``SourceError`` when the service can't be read. The result may
        include events a little farther away; callers measure the distance.
        """
        ...


class StoreEventDetailSource(Protocol):
    def details(self, event_id: int) -> StoreEventDetails:
        """Everything TCG+ shows on one event's page. Raises ``SourceError`` when it can't be read."""
        ...
