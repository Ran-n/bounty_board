#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 19:17:05.649478
Revised: 2026/11/21 19:17:05.649478

auto entry rules

Revision ID: 0015
Revises: 0014
Create Date: 2026-11-21 19:00:00.000000

Each player's automatic entry rules (a place, weekdays and event types, the
days and types as rows of their own), and the store events a player was
disarmed for by hand, which no rule arms again.
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "0015"
down_revision: str | None = "0014"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_table(
        "auto_entry_rule",
        sa.Column("id", sa.Integer(), primary_key=True),
        sa.Column("player_id", sa.Integer(), sa.ForeignKey("player.id", ondelete="CASCADE"), nullable=False),
        sa.Column("scope", sa.String(), nullable=False),
        sa.Column("store_id", sa.Integer(), sa.ForeignKey("store.id", ondelete="CASCADE")),
        sa.Column("position", sa.Integer(), nullable=False),
        sa.CheckConstraint("scope IN ('store', 'favourites', 'radius')", name="ck_auto_entry_rule_scope"),
        sa.CheckConstraint("(scope = 'store') = (store_id IS NOT NULL)", name="ck_auto_entry_rule_store"),
    )
    op.create_index("ix_auto_entry_rule_player_id", "auto_entry_rule", ["player_id"])
    op.create_index("ix_auto_entry_rule_store_id", "auto_entry_rule", ["store_id"])
    op.create_table(
        "auto_entry_rule_day",
        sa.Column("rule_id", sa.Integer(), sa.ForeignKey("auto_entry_rule.id", ondelete="CASCADE"), primary_key=True),
        sa.Column("weekday", sa.Integer(), primary_key=True),
        sa.CheckConstraint("weekday BETWEEN 0 AND 6", name="ck_auto_entry_rule_day_weekday"),
    )
    op.create_table(
        "auto_entry_rule_kind",
        sa.Column("rule_id", sa.Integer(), sa.ForeignKey("auto_entry_rule.id", ondelete="CASCADE"), primary_key=True),
        sa.Column("kind", sa.String(), primary_key=True),
    )
    op.create_table(
        "auto_entry_skip",
        sa.Column("player_id", sa.Integer(), sa.ForeignKey("player.id", ondelete="CASCADE"), primary_key=True),
        sa.Column(
            "store_event_id", sa.Integer(), sa.ForeignKey("store_event.id", ondelete="CASCADE"), primary_key=True
        ),
    )
    op.create_index("ix_auto_entry_skip_store_event_id", "auto_entry_skip", ["store_event_id"])


def downgrade() -> None:
    op.drop_index("ix_auto_entry_skip_store_event_id", table_name="auto_entry_skip")
    op.drop_table("auto_entry_skip")
    op.drop_table("auto_entry_rule_kind")
    op.drop_table("auto_entry_rule_day")
    op.drop_index("ix_auto_entry_rule_store_id", table_name="auto_entry_rule")
    op.drop_index("ix_auto_entry_rule_player_id", table_name="auto_entry_rule")
    op.drop_table("auto_entry_rule")
