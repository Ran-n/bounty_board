#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:45.857305
Revised: 2026/10/05 11:14:46.418016

prizes and ticket prices; retry venues that were not found

Revision ID: 0002
Revises: 0001
Create Date: 2026-10-05 10:30:00.000000

Venue lookups that found nothing are dropped from the cache so they are tried
again with the new, shorter fallback queries.
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "0002"
down_revision: str | None = "0001"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_table(
        "prize_tier",
        sa.Column("page_url", sa.String(), nullable=False),
        sa.Column("position", sa.Integer(), nullable=False),
        sa.Column("label", sa.String(), nullable=False),
        sa.ForeignKeyConstraint(["page_url"], ["event_page.url"], ondelete="CASCADE"),
        sa.PrimaryKeyConstraint("page_url", "position"),
    )
    op.create_table(
        "prize_item",
        sa.Column("page_url", sa.String(), nullable=False),
        sa.Column("tier_position", sa.Integer(), nullable=False),
        sa.Column("position", sa.Integer(), nullable=False),
        sa.Column("text", sa.Text(), nullable=False),
        sa.ForeignKeyConstraint(
            ["page_url", "tier_position"], ["prize_tier.page_url", "prize_tier.position"], ondelete="CASCADE"
        ),
        sa.PrimaryKeyConstraint("page_url", "tier_position", "position"),
    )
    op.create_table(
        "ticket_price",
        sa.Column("regional_id", sa.Integer(), nullable=False),
        sa.Column("amount_minor", sa.Integer(), nullable=True),
        sa.Column("currency", sa.String(), nullable=True),
        sa.Column("manual", sa.Boolean(), nullable=False),
        sa.Column("checked_at", sa.DateTime(), nullable=False),
        sa.CheckConstraint("(amount_minor IS NULL) = (currency IS NULL)", name="ck_ticket_price_amount_currency"),
        sa.ForeignKeyConstraint(["regional_id"], ["regional.id"], ondelete="CASCADE"),
        sa.PrimaryKeyConstraint("regional_id"),
    )
    op.execute("DELETE FROM venue_location WHERE latitude IS NULL OR longitude IS NULL")


def downgrade() -> None:
    op.drop_table("ticket_price")
    op.drop_table("prize_item")
    op.drop_table("prize_tier")
