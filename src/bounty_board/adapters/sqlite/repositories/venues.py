#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:09.132717
Revised: 2026/10/04 16:55:59.504160

Geocoding cache: venue text to coordinates (or a remembered "not found").
"""

import datetime as dt

from sqlalchemy import select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import VenueLocationRow
from bounty_board.domain.geo import Coordinates


class SqlVenueCache:
    def __init__(self, session: Session) -> None:
        self._s = session

    def known(self) -> dict[str, Coordinates | None]:
        """Every looked-up venue; ``None`` marks a lookup that found nothing."""
        return {
            r.query: None if r.latitude is None or r.longitude is None else Coordinates(r.latitude, r.longitude)
            for r in self._s.scalars(select(VenueLocationRow))
        }

    def put(self, query: str, coordinates: Coordinates | None, now: dt.datetime) -> None:
        self._s.merge(
            VenueLocationRow(
                query=query,
                latitude=coordinates.latitude if coordinates else None,
                longitude=coordinates.longitude if coordinates else None,
                looked_up_at=now,
            )
        )
