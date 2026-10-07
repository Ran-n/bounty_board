#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.520516
Revised: 2026/10/05 12:50:19.834609

Persistence for event pages and Regionals, including their change history.
"""

import datetime as dt

from sqlalchemy import func, select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import EventPageChangeRow, EventPageRow, RegionalChangeRow, RegionalRow
from bounty_board.domain.diff import Diff, StoredPage, StoredRegional
from bounty_board.domain.events import EventPage, FieldChange, Regional
from bounty_board.domain.tracking import TrackedPage, TrackedRegional


class SqlEventStore:
    def __init__(self, session: Session) -> None:
        self._s = session

    def is_empty(self) -> bool:
        return self._s.scalar(select(func.count()).select_from(EventPageRow)) == 0

    # ------------------------------------------------------------- pages

    def stored_pages(self) -> dict[str, StoredPage]:
        rows = self._s.scalars(select(EventPageRow))
        return {r.url: StoredPage(_page(r), r.removed_at is not None) for r in rows}

    def apply_page_diff(self, diff: Diff[str, EventPage], now: dt.datetime) -> None:
        for page in diff.added:
            self._s.add(EventPageRow(**_page_values(page), first_seen=now, last_seen=now))
        for match in diff.matched:
            row = self._s.get_one(EventPageRow, match.key)
            for name, value in _page_values(match.value).items():
                setattr(row, name, value)
            row.last_seen, row.removed_at = now, None
            self._s.add_all(_page_changes(match.key, match.changes, now))
        for url in diff.removed:
            self._s.get_one(EventPageRow, url).removed_at = now
        self._s.flush()

    def pages(self) -> list[TrackedPage]:
        changed = (
            select(EventPageChangeRow.page_url, func.max(EventPageChangeRow.detected_at).label("at"))
            .group_by(EventPageChangeRow.page_url)
            .subquery()
        )
        rows = self._s.execute(
            select(EventPageRow, changed.c.at).outerjoin(changed, changed.c.page_url == EventPageRow.url)
        )
        return [TrackedPage(_page(r), r.first_seen, r.removed_at, at) for r, at in rows]

    def add_page_changes(self, url: str, changes: tuple[FieldChange, ...], now: dt.datetime) -> None:
        self._s.add_all(_page_changes(url, changes, now))
        self._s.flush()

    def page_changes(self, url: str) -> list[tuple[dt.datetime, FieldChange]]:
        rows = self._s.scalars(
            select(EventPageChangeRow)
            .where(EventPageChangeRow.page_url == url)
            .order_by(EventPageChangeRow.detected_at.desc(), EventPageChangeRow.id.desc())
        )
        return [(r.detected_at, FieldChange(r.field, r.old_value, r.new_value)) for r in rows]

    # --------------------------------------------------------- regionals

    def stored_regionals(self, page_url: str) -> list[StoredRegional]:
        rows = self._s.scalars(select(RegionalRow).where(RegionalRow.page_url == page_url).order_by(RegionalRow.id))
        return [StoredRegional(r.id, _regional(r), r.removed_at is not None) for r in rows]

    def apply_regional_diff(self, diff: Diff[int, Regional], now: dt.datetime) -> list[int]:
        """Persist ``diff``; returns the new row IDs in the order of ``diff.added``."""
        added = [RegionalRow(**_regional_values(r), first_seen=now, last_seen=now) for r in diff.added]
        self._s.add_all(added)
        for match in diff.matched:
            row = self._s.get_one(RegionalRow, match.key)
            for name, value in _regional_values(match.value).items():
                setattr(row, name, value)
            row.last_seen, row.removed_at = now, None
            self._s.add_all(
                RegionalChangeRow(
                    regional_id=match.key, field=c.field, old_value=c.old, new_value=c.new, detected_at=now
                )
                for c in match.changes
            )
        for regional_id in diff.removed:
            self._s.get_one(RegionalRow, regional_id).removed_at = now
        self._s.flush()
        return [row.id for row in added]

    def regionals(self) -> list[TrackedRegional]:
        changed = (
            select(RegionalChangeRow.regional_id, func.max(RegionalChangeRow.detected_at).label("at"))
            .group_by(RegionalChangeRow.regional_id)
            .subquery()
        )
        rows = self._s.execute(
            select(RegionalRow, changed.c.at)
            .outerjoin(changed, changed.c.regional_id == RegionalRow.id)
            .order_by(RegionalRow.id)
        )
        return [TrackedRegional(r.id, _regional(r), r.first_seen, r.removed_at, at) for r, at in rows]

    def last_change(self, regional_id: int, field: str) -> dt.datetime | None:
        return self._s.scalar(
            select(func.max(RegionalChangeRow.detected_at)).where(
                RegionalChangeRow.regional_id == regional_id, RegionalChangeRow.field == field
            )
        )

    def changes(self, regional_id: int) -> list[tuple[dt.datetime, FieldChange]]:
        rows = self._s.scalars(
            select(RegionalChangeRow)
            .where(RegionalChangeRow.regional_id == regional_id)
            .order_by(RegionalChangeRow.detected_at.desc(), RegionalChangeRow.id.desc())
        )
        return [(r.detected_at, FieldChange(r.field, r.old_value, r.new_value)) for r in rows]


def _page(row: EventPageRow) -> EventPage:
    return EventPage(url=row.url, title=row.title, kind=row.kind, period=row.period)


def _page_values(page: EventPage) -> dict[str, str]:
    return {"url": page.url, "title": page.title, "kind": page.kind, "period": page.period}


def _page_changes(url: str, changes: tuple[FieldChange, ...], now: dt.datetime) -> list[EventPageChangeRow]:
    return [
        EventPageChangeRow(page_url=url, field=c.field, old_value=c.old, new_value=c.new, detected_at=now)
        for c in changes
    ]


def _regional(row: RegionalRow) -> Regional:
    return Regional(
        page_url=row.page_url,
        region=row.region,
        organizer=row.organizer,
        date_text=row.date_text,
        venue=row.venue,
        link=row.link,
        registration_note=row.registration_note,
    )


def _regional_values(regional: Regional) -> dict[str, str]:
    return {
        "page_url": regional.page_url,
        "region": regional.region,
        "organizer": regional.organizer,
        "date_text": regional.date_text,
        "venue": regional.venue,
        "link": regional.link,
        "registration_note": regional.registration_note,
    }
