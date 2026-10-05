#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.535786
Revised: 2026/10/04 16:56:02.889132

What the watcher knows about each event over time: when it was first seen,
whether it has disappeared, and when it last changed.
"""

import datetime as dt
from dataclasses import dataclass

from bounty_board.domain.events import EventPage, Regional


@dataclass(frozen=True, slots=True)
class TrackedPage:
    page: EventPage
    first_seen: dt.datetime
    removed_at: dt.datetime | None
    last_changed_at: dt.datetime | None


@dataclass(frozen=True, slots=True)
class TrackedRegional:
    id: int
    regional: Regional
    first_seen: dt.datetime
    removed_at: dt.datetime | None
    last_changed_at: dt.datetime | None
