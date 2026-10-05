#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.147478
Revised: 2026/10/04 16:56:01.346409

Injectable clock so time-based rules are testable.
"""

import datetime as dt
from collections.abc import Callable

type Clock = Callable[[], dt.datetime]


def utc_now() -> dt.datetime:
    return dt.datetime.now(dt.UTC)


def local_date(moment: dt.datetime) -> dt.date:
    """The user's calendar date at ``moment`` (event dates on the site are local dates)."""
    return moment.astimezone().date()
