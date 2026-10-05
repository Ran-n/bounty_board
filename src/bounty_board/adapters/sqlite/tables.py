#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.815000
Revised: 2026/10/04 16:55:59.720809

ORM tables. Alembic (adapters/sqlite/migrations) owns the schema; these mirror it.

BCNF notes (see docs/design-decisions.md):
- Derived values are never stored: a regional's start/end come from
  ``date_text``, its registration opening from ``registration_note``, and
  "last changed" from ``regional_change``.
- ``notification`` rows carry an optional ``regional_id`` / ``page_url``
  reference only; titles and bodies are what was actually sent (a historical
  record), not copies of the current event data.
"""

import datetime as dt

from sqlalchemy import Boolean, DateTime, Float, ForeignKey, Integer, String, Text, TypeDecorator
from sqlalchemy.orm import DeclarativeBase, Mapped, mapped_column


class UtcDateTime(TypeDecorator):
    """Aware UTC datetimes in, aware UTC datetimes out (SQLite drops tzinfo)."""

    impl = DateTime
    cache_ok = True

    def process_bind_param(self, value, dialect):
        if value is None:
            return None
        if value.tzinfo is None:
            raise ValueError("naive datetime passed to a UTC column")
        return value.astimezone(dt.UTC).replace(tzinfo=None)

    def process_result_value(self, value, dialect):
        return None if value is None else value.replace(tzinfo=dt.UTC)


class Base(DeclarativeBase):
    pass


class EventPageRow(Base):
    __tablename__ = "event_page"

    url: Mapped[str] = mapped_column(String, primary_key=True)
    title: Mapped[str] = mapped_column(String, nullable=False)
    kind: Mapped[str] = mapped_column(String, nullable=False, default="")
    period: Mapped[str] = mapped_column(String, nullable=False, default="")
    first_seen: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)
    last_seen: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)
    removed_at: Mapped[dt.datetime | None] = mapped_column(UtcDateTime)


class EventPageChangeRow(Base):
    __tablename__ = "event_page_change"

    id: Mapped[int] = mapped_column(Integer, primary_key=True)
    page_url: Mapped[str] = mapped_column(ForeignKey("event_page.url", ondelete="CASCADE"), nullable=False, index=True)
    field: Mapped[str] = mapped_column(String, nullable=False)
    old_value: Mapped[str] = mapped_column(Text, nullable=False)
    new_value: Mapped[str] = mapped_column(Text, nullable=False)
    detected_at: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)


class RegionalRow(Base):
    __tablename__ = "regional"

    id: Mapped[int] = mapped_column(Integer, primary_key=True)
    page_url: Mapped[str] = mapped_column(ForeignKey("event_page.url", ondelete="CASCADE"), nullable=False, index=True)
    region: Mapped[str] = mapped_column(String, nullable=False)
    organizer: Mapped[str] = mapped_column(String, nullable=False)
    date_text: Mapped[str] = mapped_column(String, nullable=False)
    venue: Mapped[str] = mapped_column(String, nullable=False)
    link: Mapped[str] = mapped_column(String, nullable=False)
    registration_note: Mapped[str] = mapped_column(Text, nullable=False, default="")
    first_seen: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)
    last_seen: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)
    removed_at: Mapped[dt.datetime | None] = mapped_column(UtcDateTime)


class RegionalChangeRow(Base):
    __tablename__ = "regional_change"

    id: Mapped[int] = mapped_column(Integer, primary_key=True)
    regional_id: Mapped[int] = mapped_column(ForeignKey("regional.id", ondelete="CASCADE"), nullable=False, index=True)
    field: Mapped[str] = mapped_column(String, nullable=False)
    old_value: Mapped[str] = mapped_column(Text, nullable=False)
    new_value: Mapped[str] = mapped_column(Text, nullable=False)
    detected_at: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)


class NotificationRow(Base):
    __tablename__ = "notification"

    id: Mapped[int] = mapped_column(Integer, primary_key=True)
    created_at: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False, index=True)
    kind: Mapped[str] = mapped_column(String, nullable=False)
    title: Mapped[str] = mapped_column(String, nullable=False)
    body: Mapped[str] = mapped_column(Text, nullable=False)
    link: Mapped[str] = mapped_column(String, nullable=False, default="")
    regional_id: Mapped[int | None] = mapped_column(ForeignKey("regional.id", ondelete="SET NULL"), index=True)
    page_url: Mapped[str | None] = mapped_column(ForeignKey("event_page.url", ondelete="SET NULL"))
    read_at: Mapped[dt.datetime | None] = mapped_column(UtcDateTime)


class DeliveryRow(Base):
    __tablename__ = "delivery"

    notification_id: Mapped[int] = mapped_column(ForeignKey("notification.id", ondelete="CASCADE"), primary_key=True)
    channel: Mapped[str] = mapped_column(String, primary_key=True)
    ok: Mapped[bool] = mapped_column(Boolean, nullable=False)
    error: Mapped[str] = mapped_column(Text, nullable=False, default="")
    attempted_at: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)


class CheckRunRow(Base):
    __tablename__ = "check_run"

    id: Mapped[int] = mapped_column(Integer, primary_key=True)
    started_at: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False, index=True)
    finished_at: Mapped[dt.datetime | None] = mapped_column(UtcDateTime)
    ok: Mapped[bool | None] = mapped_column(Boolean)
    pages_found: Mapped[int] = mapped_column(Integer, nullable=False, default=0)
    regionals_found: Mapped[int] = mapped_column(Integer, nullable=False, default=0)
    alerts: Mapped[int] = mapped_column(Integer, nullable=False, default=0)
    error: Mapped[str] = mapped_column(Text, nullable=False, default="")


class VenueLocationRow(Base):
    """Geocoding cache. ``latitude``/``longitude`` are NULL when the lookup found nothing."""

    __tablename__ = "venue_location"

    query: Mapped[str] = mapped_column(String, primary_key=True)
    latitude: Mapped[float | None] = mapped_column(Float)
    longitude: Mapped[float | None] = mapped_column(Float)
    looked_up_at: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)
