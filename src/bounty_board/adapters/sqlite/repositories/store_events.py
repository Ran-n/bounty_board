#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:25.826168
Revised: 2026/11/15 00:17:38.092129

Persistence for store events (Bandai TCG+), their stores and change history.
"""

import datetime as dt
import logging
import re
from zoneinfo import ZoneInfo

from sqlalchemy import func, select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import StoreEventChangeRow, StoreEventRow, StoreRow
from bounty_board.domain.diff import Diff
from bounty_board.domain.events import FieldChange
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.pricing import Money
from bounty_board.domain.store_events import StoredStoreEvent, StoreEvent, TrackedStoreEvent

logger = logging.getLogger("bounty_board.adapters.sqlite.repositories.store_events")

_OFFSET = re.compile(r"([+-])(\d{2}):(\d{2})")


class SqlStoreEventStore:
    def __init__(self, session: Session) -> None:
        self._s = session

    def stored(self) -> dict[int, StoredStoreEvent]:
        rows = self._s.execute(select(StoreEventRow, StoreRow).join(StoreRow, StoreRow.id == StoreEventRow.store_id))
        return {e.id: StoredStoreEvent(_event(e, s), e.removed_at is not None) for e, s in rows}

    def apply_diff(self, diff: Diff[int, StoreEvent], now: dt.datetime) -> None:
        stores = {event.store_id: event for event in [*diff.added, *(m.value for m in diff.matched)]}
        for event in stores.values():  # a store runs many events: one write each, with its newest name and link
            self._s.merge(StoreRow(id=event.store_id, name=event.store_name, link=event.store_link))
        self._s.flush()
        for event in diff.added:
            self._s.add(StoreEventRow(id=event.id, **_values(event), first_seen=now, last_seen=now))
        for match in diff.matched:
            row = self._s.get_one(StoreEventRow, match.key)
            for name, value in _values(match.value).items():
                setattr(row, name, value)
            row.last_seen, row.removed_at = now, None
            self._s.add_all(
                StoreEventChangeRow(
                    event_id=match.key, field=c.field, old_value=c.old, new_value=c.new, detected_at=now
                )
                for c in match.changes
            )
        for event_id in diff.removed:
            self._s.get_one(StoreEventRow, event_id).removed_at = now
        self._s.flush()

    def tracked(self) -> list[TrackedStoreEvent]:
        changed = (
            select(StoreEventChangeRow.event_id, func.max(StoreEventChangeRow.detected_at).label("at"))
            .group_by(StoreEventChangeRow.event_id)
            .subquery()
        )
        rows = self._s.execute(
            select(StoreEventRow, StoreRow, changed.c.at)
            .join(StoreRow, StoreRow.id == StoreEventRow.store_id)
            .outerjoin(changed, changed.c.event_id == StoreEventRow.id)
            .order_by(StoreEventRow.starts_at, StoreEventRow.id)
        )
        return [TrackedStoreEvent(_event(e, s), e.first_seen, e.removed_at, at) for e, s, at in rows]

    def last_sync(self) -> dt.datetime | None:
        return self._s.scalar(select(func.max(StoreEventRow.last_seen)))

    def last_change(self, event_id: int, field: str) -> dt.datetime | None:
        return self._s.scalar(
            select(func.max(StoreEventChangeRow.detected_at)).where(
                StoreEventChangeRow.event_id == event_id, StoreEventChangeRow.field == field
            )
        )

    def changes(self, event_id: int) -> list[tuple[dt.datetime, FieldChange]]:
        rows = self._s.scalars(
            select(StoreEventChangeRow)
            .where(StoreEventChangeRow.event_id == event_id)
            .order_by(StoreEventChangeRow.detected_at.desc(), StoreEventChangeRow.id.desc())
        )
        return [(r.detected_at, FieldChange(r.field, r.old_value, r.new_value)) for r in rows]

    def store_names(self) -> dict[int, str]:
        return {r.id: r.name for r in self._s.scalars(select(StoreRow))}


def _event(row: StoreEventRow, store: StoreRow) -> StoreEvent:
    zone = _zone(row.timezone)
    return StoreEvent(
        id=row.id,
        store_id=store.id,
        store_name=store.name,
        series=row.series,
        starts_at=row.starts_at.astimezone(zone),
        address=row.address,
        coordinates=Coordinates(row.latitude, row.longitude)
        if row.latitude is not None and row.longitude is not None
        else None,
        entry_fee=Money(row.fee_minor, row.fee_currency)
        if row.fee_minor is not None and row.fee_currency is not None
        else None,
        capacity=row.capacity,
        lottery=row.lottery,
        registration_opens_at=row.registration_opens_at,
        cancelled=row.cancelled,
        store_link=store.link,
        listed_at=row.listed_at,
    )


def _values(event: StoreEvent) -> dict[str, object]:
    place, fee = event.coordinates, event.entry_fee
    return {
        "store_id": event.store_id,
        "series": event.series,
        "starts_at": event.starts_at,
        "timezone": _zone_name(event.starts_at),
        "address": event.address,
        "latitude": place.latitude if place else None,
        "longitude": place.longitude if place else None,
        "fee_minor": fee.amount_minor if fee else None,
        "fee_currency": fee.currency if fee else None,
        "capacity": event.capacity,
        "lottery": event.lottery,
        "registration_opens_at": event.registration_opens_at,
        "cancelled": event.cancelled,
        "listed_at": event.listed_at,
    }


def _zone_name(moment: dt.datetime) -> str:
    """The clock ``moment`` is on: an IANA name, else its fixed UTC offset ("+05:30"; "UTC" for none)."""
    zone = moment.tzinfo
    if isinstance(zone, ZoneInfo):
        return zone.key
    offset = moment.utcoffset()
    if offset is None:
        logger.warning("store event time without a time zone stored as UTC")
        return "UTC"
    minutes = round(offset.total_seconds() / 60)
    if not minutes:
        return "UTC"
    sign, minutes = ("-" if minutes < 0 else "+"), abs(minutes)
    return f"{sign}{minutes // 60:02d}:{minutes % 60:02d}"


def _zone(name: str) -> dt.tzinfo:
    """The clock ``_zone_name`` stored."""
    offset = _OFFSET.fullmatch(name)
    if offset is None:
        return ZoneInfo(name)
    sign, hours, minutes = offset.groups()
    delta = dt.timedelta(hours=int(hours), minutes=int(minutes))
    return dt.timezone(-delta if sign == "-" else delta)
