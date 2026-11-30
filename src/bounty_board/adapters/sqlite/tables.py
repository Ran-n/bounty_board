#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.815000
Revised: 2026/11/21 19:17:20.040561

ORM tables. Alembic (adapters/sqlite/migrations) owns the schema; these mirror it.

BCNF notes (see the "BCNF" paragraph of docs/architecture.md):
- Derived values are never stored: a regional's start/end come from
  ``date_text``, its registration opening from ``registration_note``, and
  "last changed" from ``regional_change``.
- ``notification`` rows carry an optional ``regional_id`` / ``page_url`` /
  ``store_event_id`` / ``product_id`` reference only; titles and bodies are what was actually sent (a historical
  record), not copies of the current event data.
- Prizes belong to the tournament *page* (every event on it shares them), so
  ``prize_tier`` / ``prize_item`` and ``prize_picture`` / ``prize_picture_image``
  hang off ``event_page``, not ``regional``.
- A Regional's tournament type (Regional, Treasure Cup, ...) is derived from
  its page's title, never stored.
- ``ticket_price`` amount and currency are both set or both NULL (NULL = page
  read, no price shown); a CHECK enforces it.
- Store events (Bandai TCG+) keep TCG+'s own IDs as keys. A store's name and
  link depend on the store alone, so they live in ``store``, not on each event.
  Fee amount/currency and latitude/longitude are pairs, both set or both NULL.
  ``starts_at`` is UTC; ``timezone`` is the store's, to show local times: an IANA name, or a fixed offset
  ("+05:30") when the event's clock had no name.
- ``attendance`` is all key: a row says that player is going to that tournament.
- ``auto_entry`` (a player armed for a store event) keeps only when it was armed: the opening time is the event's
  ``registration_opens_at``, never copied.
- A player's automatic entry rules keep their weekdays and event types as rows of ``auto_entry_rule_day`` and
  ``auto_entry_rule_kind``, not lists in one column; a CHECK ties ``store_id`` to the "store" scope.
  ``auto_entry_skip`` is all key: that player was disarmed by hand for that event.
- Products have no ID on the site; ``id`` is ours and (``link``, ``title``) is the
  other candidate key. Their shop tags are rows of ``product_tag`` (site order
  in ``position``), not a list in one column. ``announced`` records whether the
  product was news when first seen, decided then (it can't be told later). The
  time of the latest read of the list is ``MAX(product.last_seen)``.
"""

import datetime as dt

from sqlalchemy import (
    Boolean,
    CheckConstraint,
    Date,
    DateTime,
    Float,
    ForeignKey,
    ForeignKeyConstraint,
    Integer,
    String,
    Text,
    TypeDecorator,
    UniqueConstraint,
)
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
    page_url: Mapped[str | None] = mapped_column(ForeignKey("event_page.url", ondelete="SET NULL"), index=True)
    store_event_id: Mapped[int | None] = mapped_column(ForeignKey("store_event.id", ondelete="SET NULL"), index=True)
    product_id: Mapped[int | None] = mapped_column(ForeignKey("product.id", ondelete="SET NULL"), index=True)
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
    store_events_found: Mapped[int] = mapped_column(Integer, nullable=False, default=0)


class VenueLocationRow(Base):
    """Geocoding cache. ``latitude``/``longitude`` are NULL when the lookup found nothing; ``country``
    (ISO code) is empty when the lookup gave none and NULL for rows looked up before countries were kept."""

    __tablename__ = "venue_location"

    query: Mapped[str] = mapped_column(String, primary_key=True)
    latitude: Mapped[float | None] = mapped_column(Float)
    longitude: Mapped[float | None] = mapped_column(Float)
    looked_up_at: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)
    country: Mapped[str | None] = mapped_column(String)


class PrizeTierRow(Base):
    __tablename__ = "prize_tier"

    page_url: Mapped[str] = mapped_column(ForeignKey("event_page.url", ondelete="CASCADE"), primary_key=True)
    position: Mapped[int] = mapped_column(Integer, primary_key=True)
    label: Mapped[str] = mapped_column(String, nullable=False)


class PrizeItemRow(Base):
    __tablename__ = "prize_item"
    __table_args__ = (
        ForeignKeyConstraint(
            ["page_url", "tier_position"], ["prize_tier.page_url", "prize_tier.position"], ondelete="CASCADE"
        ),
    )

    page_url: Mapped[str] = mapped_column(String, primary_key=True)
    tier_position: Mapped[int] = mapped_column(Integer, primary_key=True)
    position: Mapped[int] = mapped_column(Integer, primary_key=True)
    text: Mapped[str] = mapped_column(Text, nullable=False)


class PrizePictureRow(Base):
    __tablename__ = "prize_picture"

    page_url: Mapped[str] = mapped_column(ForeignKey("event_page.url", ondelete="CASCADE"), primary_key=True)
    position: Mapped[int] = mapped_column(Integer, primary_key=True)
    caption: Mapped[str] = mapped_column(String, nullable=False)


class PrizePictureImageRow(Base):
    __tablename__ = "prize_picture_image"
    __table_args__ = (
        ForeignKeyConstraint(
            ["page_url", "picture_position"], ["prize_picture.page_url", "prize_picture.position"], ondelete="CASCADE"
        ),
    )

    page_url: Mapped[str] = mapped_column(String, primary_key=True)
    picture_position: Mapped[int] = mapped_column(Integer, primary_key=True)
    position: Mapped[int] = mapped_column(Integer, primary_key=True)
    url: Mapped[str] = mapped_column(String, nullable=False)


class PlayerRow(Base):
    """Details typed into registration forms. ``birth_date`` is ISO text (or empty), as typed and checked."""

    __tablename__ = "player"

    id: Mapped[int] = mapped_column(Integer, primary_key=True)
    first_name: Mapped[str] = mapped_column(String, nullable=False, default="")
    last_name: Mapped[str] = mapped_column(String, nullable=False, default="")
    bandai_id: Mapped[str] = mapped_column(String, nullable=False, default="")
    username: Mapped[str] = mapped_column(String, nullable=False, default="")
    email: Mapped[str] = mapped_column(String, nullable=False, default="")
    phone_country: Mapped[str] = mapped_column(String, nullable=False, default="")
    phone: Mapped[str] = mapped_column(String, nullable=False, default="")
    country: Mapped[str] = mapped_column(String, nullable=False, default="")
    birth_date: Mapped[str] = mapped_column(String, nullable=False, default="")
    email_alerts: Mapped[bool] = mapped_column(Boolean, nullable=False, default=False)
    alert_email: Mapped[str] = mapped_column(String, nullable=False, default="")
    """Empty = ``email``."""
    telegram_chat_id: Mapped[str] = mapped_column(String, nullable=False, default="")
    telegram_alerts: Mapped[bool] = mapped_column(Boolean, nullable=False, default=False)


class AttendanceRow(Base):
    """A player going to a tournament (they got a ticket)."""

    __tablename__ = "attendance"

    regional_id: Mapped[int] = mapped_column(ForeignKey("regional.id", ondelete="CASCADE"), primary_key=True)
    player_id: Mapped[int] = mapped_column(ForeignKey("player.id", ondelete="CASCADE"), primary_key=True, index=True)


class AutoEntryRow(Base):
    """A player armed to be entered in a store event the moment its registration opens."""

    __tablename__ = "auto_entry"

    player_id: Mapped[int] = mapped_column(ForeignKey("player.id", ondelete="CASCADE"), primary_key=True)
    store_event_id: Mapped[int] = mapped_column(
        ForeignKey("store_event.id", ondelete="CASCADE"), primary_key=True, index=True
    )
    armed_at: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)
    """Orders who is entered first."""


class AutoEntryRuleRow(Base):
    """One of a player's automatic entry rules: a place (one store, favourites, the alert radius)."""

    __tablename__ = "auto_entry_rule"
    __table_args__ = (
        CheckConstraint("scope IN ('store', 'favourites', 'radius')", name="ck_auto_entry_rule_scope"),
        CheckConstraint("(scope = 'store') = (store_id IS NOT NULL)", name="ck_auto_entry_rule_store"),
    )

    id: Mapped[int] = mapped_column(Integer, primary_key=True)
    player_id: Mapped[int] = mapped_column(ForeignKey("player.id", ondelete="CASCADE"), nullable=False, index=True)
    scope: Mapped[str] = mapped_column(String, nullable=False)
    store_id: Mapped[int | None] = mapped_column(ForeignKey("store.id", ondelete="CASCADE"), index=True)
    position: Mapped[int] = mapped_column(Integer, nullable=False)


class AutoEntryRuleDayRow(Base):
    """A weekday a rule covers (0 = Monday)."""

    __tablename__ = "auto_entry_rule_day"
    __table_args__ = (CheckConstraint("weekday BETWEEN 0 AND 6", name="ck_auto_entry_rule_day_weekday"),)

    rule_id: Mapped[int] = mapped_column(ForeignKey("auto_entry_rule.id", ondelete="CASCADE"), primary_key=True)
    weekday: Mapped[int] = mapped_column(Integer, primary_key=True)


class AutoEntryRuleKindRow(Base):
    """An event type a rule covers, as the alert settings name it."""

    __tablename__ = "auto_entry_rule_kind"

    rule_id: Mapped[int] = mapped_column(ForeignKey("auto_entry_rule.id", ondelete="CASCADE"), primary_key=True)
    kind: Mapped[str] = mapped_column(String, primary_key=True)


class AutoEntrySkipRow(Base):
    """A store event the user disarmed by hand for a player: no rule arms it again."""

    __tablename__ = "auto_entry_skip"

    player_id: Mapped[int] = mapped_column(ForeignKey("player.id", ondelete="CASCADE"), primary_key=True)
    store_event_id: Mapped[int] = mapped_column(
        ForeignKey("store_event.id", ondelete="CASCADE"), primary_key=True, index=True
    )


class TicketPriceRow(Base):
    __tablename__ = "ticket_price"
    __table_args__ = (
        CheckConstraint("(amount_minor IS NULL) = (currency IS NULL)", name="ck_ticket_price_amount_currency"),
    )

    regional_id: Mapped[int] = mapped_column(ForeignKey("regional.id", ondelete="CASCADE"), primary_key=True)
    amount_minor: Mapped[int | None] = mapped_column(Integer)
    currency: Mapped[str | None] = mapped_column(String)
    checked_at: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)


class StoreRow(Base):
    """A game store as TCG+ knows it (``id`` = TCG+ organizer ID)."""

    __tablename__ = "store"

    id: Mapped[int] = mapped_column(Integer, primary_key=True, autoincrement=False)
    name: Mapped[str] = mapped_column(String, nullable=False)
    link: Mapped[str] = mapped_column(String, nullable=False, default="")


class StoreEventRow(Base):
    """One store event (``id`` = TCG+ event ID)."""

    __tablename__ = "store_event"
    __table_args__ = (
        CheckConstraint("(fee_minor IS NULL) = (fee_currency IS NULL)", name="ck_store_event_fee"),
        CheckConstraint("(latitude IS NULL) = (longitude IS NULL)", name="ck_store_event_coordinates"),
    )

    id: Mapped[int] = mapped_column(Integer, primary_key=True, autoincrement=False)
    store_id: Mapped[int] = mapped_column(ForeignKey("store.id", ondelete="CASCADE"), nullable=False, index=True)
    series: Mapped[str] = mapped_column(String, nullable=False)
    starts_at: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)
    timezone: Mapped[str] = mapped_column(String, nullable=False)
    address: Mapped[str] = mapped_column(String, nullable=False)
    latitude: Mapped[float | None] = mapped_column(Float)
    longitude: Mapped[float | None] = mapped_column(Float)
    fee_minor: Mapped[int | None] = mapped_column(Integer)
    fee_currency: Mapped[str | None] = mapped_column(String)
    capacity: Mapped[int | None] = mapped_column(Integer)
    lottery: Mapped[bool] = mapped_column(Boolean, nullable=False)
    registration_opens_at: Mapped[dt.datetime | None] = mapped_column(UtcDateTime)
    cancelled: Mapped[bool] = mapped_column(Boolean, nullable=False)
    listed_at: Mapped[dt.datetime | None] = mapped_column(UtcDateTime)
    first_seen: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)
    last_seen: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)
    removed_at: Mapped[dt.datetime | None] = mapped_column(UtcDateTime)


class StoreEventChangeRow(Base):
    __tablename__ = "store_event_change"

    id: Mapped[int] = mapped_column(Integer, primary_key=True)
    event_id: Mapped[int] = mapped_column(ForeignKey("store_event.id", ondelete="CASCADE"), nullable=False, index=True)
    field: Mapped[str] = mapped_column(String, nullable=False)
    old_value: Mapped[str] = mapped_column(Text, nullable=False)
    new_value: Mapped[str] = mapped_column(Text, nullable=False)
    detected_at: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)


class ProductRow(Base):
    """One product of the official product list. ``release_date`` is NULL while the site gives none;
    ``announced`` says whether it was news when first seen."""

    __tablename__ = "product"
    __table_args__ = (UniqueConstraint("link", "title", name="uq_product_link_title"),)

    id: Mapped[int] = mapped_column(Integer, primary_key=True)
    link: Mapped[str] = mapped_column(String, nullable=False)
    title: Mapped[str] = mapped_column(String, nullable=False)
    category: Mapped[str] = mapped_column(String, nullable=False)
    release_date: Mapped[dt.date | None] = mapped_column(Date)
    price: Mapped[str] = mapped_column(String, nullable=False, default="")
    image: Mapped[str] = mapped_column(String, nullable=False, default="")
    announced: Mapped[bool] = mapped_column(Boolean, nullable=False, default=False)
    first_seen: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)
    last_seen: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)


class ProductTagRow(Base):
    """Where a product is sold ("PREMIUM BANDAI"), in the site's order."""

    __tablename__ = "product_tag"
    __table_args__ = (UniqueConstraint("product_id", "tag", name="uq_product_tag"),)

    product_id: Mapped[int] = mapped_column(ForeignKey("product.id", ondelete="CASCADE"), primary_key=True)
    position: Mapped[int] = mapped_column(Integer, primary_key=True)
    tag: Mapped[str] = mapped_column(String, nullable=False)


class ProductChangeRow(Base):
    __tablename__ = "product_change"

    id: Mapped[int] = mapped_column(Integer, primary_key=True)
    product_id: Mapped[int] = mapped_column(ForeignKey("product.id", ondelete="CASCADE"), nullable=False, index=True)
    field: Mapped[str] = mapped_column(String, nullable=False)
    old_value: Mapped[str] = mapped_column(Text, nullable=False)
    new_value: Mapped[str] = mapped_column(Text, nullable=False)
    detected_at: Mapped[dt.datetime] = mapped_column(UtcDateTime, nullable=False)
