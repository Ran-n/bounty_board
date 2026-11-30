#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:17:17.006482
Revised: 2026/11/21 18:34:25.902189

auto entry

Revision ID: 0014
Revises: 0013
Create Date: 2026-11-21 18:00:00.000000

Players armed to be entered in a store event the moment its registration
opens. Deleting the player or the event deletes the arm.
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "0014"
down_revision: str | None = "0013"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_table(
        "auto_entry",
        sa.Column("player_id", sa.Integer(), sa.ForeignKey("player.id", ondelete="CASCADE"), primary_key=True),
        sa.Column(
            "store_event_id", sa.Integer(), sa.ForeignKey("store_event.id", ondelete="CASCADE"), primary_key=True
        ),
        sa.Column("armed_at", sa.DateTime(), nullable=False),
    )
    op.create_index("ix_auto_entry_store_event_id", "auto_entry", ["store_event_id"])


def downgrade() -> None:
    op.drop_index("ix_auto_entry_store_event_id", table_name="auto_entry")
    op.drop_table("auto_entry")
