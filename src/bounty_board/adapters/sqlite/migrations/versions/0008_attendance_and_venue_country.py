#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 16:17:43.562804
Revised: 2026/10/07 16:17:43.562804

who is going to which tournament, and each venue's country

Revision ID: 0008
Revises: 0007
Create Date: 2026-10-07 16:00:00.000000

``attendance`` marks the players going to a tournament. ``venue_location``
gains the venue's country (ISO code, for the map's flags); rows looked up
before keep NULL there, so they get looked up again.
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "0008"
down_revision: str | None = "0007"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_table(
        "attendance",
        sa.Column("regional_id", sa.Integer(), sa.ForeignKey("regional.id", ondelete="CASCADE"), primary_key=True),
        sa.Column("player_id", sa.Integer(), sa.ForeignKey("player.id", ondelete="CASCADE"), primary_key=True),
    )
    op.create_index("ix_attendance_player_id", "attendance", ["player_id"])
    op.add_column("venue_location", sa.Column("country", sa.String(), nullable=True))


def downgrade() -> None:
    with op.batch_alter_table("venue_location") as batch:
        batch.drop_column("country")
    op.drop_index("ix_attendance_player_id", table_name="attendance")
    op.drop_table("attendance")
