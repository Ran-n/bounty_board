#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:09.132717
Revised: 2026/10/07 16:17:24.195565

Geocoding cache: venue text to coordinates and country (or a remembered "not found").
"""

import datetime as dt

from sqlalchemy import select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import VenueLocationRow
from bounty_board.domain.geo import Coordinates, Place


class SqlVenueCache:
    def __init__(self, session: Session) -> None:
        self._s = session

    def known(self) -> dict[str, Coordinates | None]:
        """Every looked-up venue; ``None`` marks a lookup that found nothing."""
        return {
            r.query: None if r.latitude is None or r.longitude is None else Coordinates(r.latitude, r.longitude)
            for r in self._s.scalars(select(VenueLocationRow))
        }

    def countries(self) -> dict[str, str | None]:
        """Country code per looked-up venue: empty when the lookup gave none, ``None`` when never asked."""
        return {r.query: r.country for r in self._s.scalars(select(VenueLocationRow))}

    def put(self, query: str, place: Place | None, now: dt.datetime) -> None:
        self._s.merge(
            VenueLocationRow(
                query=query,
                latitude=place.coordinates.latitude if place else None,
                longitude=place.coordinates.longitude if place else None,
                country=place.country if place else "",
                looked_up_at=now,
            )
        )
