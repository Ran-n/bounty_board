#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:25.896515
Revised: 2026/10/06 11:06:25.896515

store events from Bandai TCG+

Revision ID: 0007
Revises: 0006
Create Date: 2026-10-06 12:00:00.000000

Stores and their events keep TCG+'s IDs. Notifications can point at a store
event (so reminders are sent once), and each check run counts the store
events it found.
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "0007"
down_revision: str | None = "0006"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_table(
        "store",
        sa.Column("id", sa.Integer(), autoincrement=False, nullable=False),
        sa.Column("name", sa.String(), nullable=False),
        sa.Column("link", sa.String(), nullable=False, server_default=""),
        sa.PrimaryKeyConstraint("id"),
    )
    op.create_table(
        "store_event",
        sa.Column("id", sa.Integer(), autoincrement=False, nullable=False),
        sa.Column("store_id", sa.Integer(), nullable=False),
        sa.Column("series", sa.String(), nullable=False),
        sa.Column("starts_at", sa.DateTime(), nullable=False),
        sa.Column("timezone", sa.String(), nullable=False),
        sa.Column("address", sa.String(), nullable=False),
        sa.Column("latitude", sa.Float(), nullable=True),
        sa.Column("longitude", sa.Float(), nullable=True),
        sa.Column("fee_minor", sa.Integer(), nullable=True),
        sa.Column("fee_currency", sa.String(), nullable=True),
        sa.Column("capacity", sa.Integer(), nullable=True),
        sa.Column("lottery", sa.Boolean(), nullable=False),
        sa.Column("registration_opens_at", sa.DateTime(), nullable=True),
        sa.Column("cancelled", sa.Boolean(), nullable=False),
        sa.Column("listed_at", sa.DateTime(), nullable=True),
        sa.Column("first_seen", sa.DateTime(), nullable=False),
        sa.Column("last_seen", sa.DateTime(), nullable=False),
        sa.Column("removed_at", sa.DateTime(), nullable=True),
        sa.CheckConstraint("(fee_minor IS NULL) = (fee_currency IS NULL)", name="ck_store_event_fee"),
        sa.CheckConstraint("(latitude IS NULL) = (longitude IS NULL)", name="ck_store_event_coordinates"),
        sa.ForeignKeyConstraint(["store_id"], ["store.id"], ondelete="CASCADE"),
        sa.PrimaryKeyConstraint("id"),
    )
    op.create_index("ix_store_event_store_id", "store_event", ["store_id"])
    op.create_table(
        "store_event_change",
        sa.Column("id", sa.Integer(), nullable=False),
        sa.Column("event_id", sa.Integer(), nullable=False),
        sa.Column("field", sa.String(), nullable=False),
        sa.Column("old_value", sa.Text(), nullable=False),
        sa.Column("new_value", sa.Text(), nullable=False),
        sa.Column("detected_at", sa.DateTime(), nullable=False),
        sa.ForeignKeyConstraint(["event_id"], ["store_event.id"], ondelete="CASCADE"),
        sa.PrimaryKeyConstraint("id"),
    )
    op.create_index("ix_store_event_change_event_id", "store_event_change", ["event_id"])
    with op.batch_alter_table("notification") as batch:
        batch.add_column(sa.Column("store_event_id", sa.Integer(), nullable=True))
        batch.create_foreign_key(
            "fk_notification_store_event_id", "store_event", ["store_event_id"], ["id"], ondelete="SET NULL"
        )
        batch.create_index("ix_notification_store_event_id", ["store_event_id"])
    with op.batch_alter_table("check_run") as batch:
        batch.add_column(sa.Column("store_events_found", sa.Integer(), nullable=False, server_default="0"))


def downgrade() -> None:
    with op.batch_alter_table("check_run") as batch:
        batch.drop_column("store_events_found")
    with op.batch_alter_table("notification") as batch:
        batch.drop_index("ix_notification_store_event_id")
        batch.drop_constraint("fk_notification_store_event_id", type_="foreignkey")
        batch.drop_column("store_event_id")
    op.drop_index("ix_store_event_change_event_id", "store_event_change")
    op.drop_table("store_event_change")
    op.drop_index("ix_store_event_store_id", "store_event")
    op.drop_table("store_event")
    op.drop_table("store")
