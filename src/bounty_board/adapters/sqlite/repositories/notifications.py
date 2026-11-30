#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.593918
Revised: 2026/11/15 00:17:37.474587

Persistence for sent notifications and their per-channel delivery results.
"""

import datetime as dt

from sqlalchemy import ColumnElement, func, select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import DeliveryRow, NotificationRow
from bounty_board.application.ports.store import Delivery, NewNotification, NotificationRecord


class SqlNotificationLog:
    def __init__(self, session: Session) -> None:
        self._s = session

    def add(self, notification: NewNotification, now: dt.datetime) -> int:
        row = NotificationRow(
            created_at=now,
            kind=notification.kind,
            title=notification.title,
            body=notification.body,
            link=notification.link,
            regional_id=notification.regional_id,
            page_url=notification.page_url,
            store_event_id=notification.store_event_id,
            product_id=notification.product_id,
        )
        self._s.add(row)
        self._s.flush()
        return row.id

    def add_delivery(self, notification_id: int, delivery: Delivery, now: dt.datetime) -> None:
        self._s.merge(
            DeliveryRow(
                notification_id=notification_id,
                channel=delivery.channel,
                ok=delivery.ok,
                error=delivery.error,
                attempted_at=now,
            )
        )

    def sent_since(self, kind: str, regional_id: int, since: dt.datetime | None) -> bool:
        return self._sent(NotificationRow.regional_id == regional_id, kind, since)

    def sent_for_store_event(self, kind: str, event_id: int, since: dt.datetime | None) -> bool:
        return self._sent(NotificationRow.store_event_id == event_id, kind, since)

    def sent_for_page(self, kind: str, page_url: str, since: dt.datetime | None) -> bool:
        return self._sent(NotificationRow.page_url == page_url, kind, since)

    def sent_for_product(self, kind: str, product_id: int, since: dt.datetime | None) -> bool:
        return self._sent(NotificationRow.product_id == product_id, kind, since)

    def _sent(self, about: ColumnElement[bool], kind: str, since: dt.datetime | None) -> bool:
        """Whether an alert of ``kind`` matching ``about`` was logged at or after ``since`` (ever, when ``None``)."""
        query = select(func.count()).where(NotificationRow.kind == kind, about)
        if since is not None:
            query = query.where(NotificationRow.created_at >= since)
        return bool(self._s.scalar(query))

    def recent(self, limit: int = 200) -> list[NotificationRecord]:
        rows = list(self._s.scalars(select(NotificationRow).order_by(NotificationRow.id.desc()).limit(limit)))
        deliveries: dict[int, list[Delivery]] = {}
        if rows:
            for d in self._s.scalars(
                select(DeliveryRow)
                .where(DeliveryRow.notification_id.in_([r.id for r in rows]))
                .order_by(DeliveryRow.channel)
            ):
                deliveries.setdefault(d.notification_id, []).append(Delivery(d.channel, d.ok, d.error))
        return [
            NotificationRecord(
                id=r.id,
                created_at=r.created_at,
                kind=r.kind,
                title=r.title,
                body=r.body,
                link=r.link,
                read=r.read_at is not None,
                deliveries=tuple(deliveries.get(r.id, ())),
            )
            for r in rows
        ]

    def unread_count(self) -> int:
        return self._s.scalar(select(func.count()).where(NotificationRow.read_at.is_(None))) or 0

    def mark_all_read(self, now: dt.datetime) -> int:
        # Query.update returns the matched row count in its stubs; Session.execute only gives a Result, with no rowcount
        return self._s.query(NotificationRow).where(NotificationRow.read_at.is_(None)).update({"read_at": now})
