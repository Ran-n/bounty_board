#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.958211
Revised: 2026/10/05 11:15:03.958211

prize pictures and saved players

Revision ID: 0003
Revises: 0002
Create Date: 2026-10-05 11:30:00.000000

Stored prize tables are cleared so the next start re-reads every page and
stores its prizes and pictures together (the scheduler checks at start-up
when a listed tournament has no prizes).
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "0003"
down_revision: str | None = "0002"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_table(
        "prize_picture",
        sa.Column("page_url", sa.String(), nullable=False),
        sa.Column("position", sa.Integer(), nullable=False),
        sa.Column("caption", sa.String(), nullable=False),
        sa.ForeignKeyConstraint(["page_url"], ["event_page.url"], ondelete="CASCADE"),
        sa.PrimaryKeyConstraint("page_url", "position"),
    )
    op.create_table(
        "prize_picture_image",
        sa.Column("page_url", sa.String(), nullable=False),
        sa.Column("picture_position", sa.Integer(), nullable=False),
        sa.Column("position", sa.Integer(), nullable=False),
        sa.Column("url", sa.String(), nullable=False),
        sa.ForeignKeyConstraint(
            ["page_url", "picture_position"], ["prize_picture.page_url", "prize_picture.position"], ondelete="CASCADE"
        ),
        sa.PrimaryKeyConstraint("page_url", "picture_position", "position"),
    )
    op.execute("DELETE FROM prize_item")
    op.execute("DELETE FROM prize_tier")
    op.create_table(
        "player",
        sa.Column("id", sa.Integer(), nullable=False),
        sa.Column("first_name", sa.String(), nullable=False),
        sa.Column("last_name", sa.String(), nullable=False),
        sa.Column("bandai_id", sa.String(), nullable=False),
        sa.Column("email", sa.String(), nullable=False),
        sa.Column("phone", sa.String(), nullable=False),
        sa.Column("country", sa.String(), nullable=False),
        sa.Column("birth_date", sa.String(), nullable=False),
        sa.PrimaryKeyConstraint("id"),
    )


def downgrade() -> None:
    op.drop_table("player")
    op.drop_table("prize_picture_image")
    op.drop_table("prize_picture")
