#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 22:34:11.797455
Revised: 2026/10/27 22:34:11.797455

player telegram alerts switch

Revision ID: 0012
Revises: 0011
Create Date: 2026-10-27 20:00:00.000000

Telegram alerts get their own on/off switch, like email: the chat ID stays
saved while they're off. Players who already have a chat ID keep getting them.
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "0012"
down_revision: str | None = "0011"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    with op.batch_alter_table("player") as batch:
        batch.add_column(sa.Column("telegram_alerts", sa.Boolean(), nullable=False, server_default=sa.false()))
    op.execute("UPDATE player SET telegram_alerts = 1 WHERE telegram_chat_id != ''")


def downgrade() -> None:
    with op.batch_alter_table("player") as batch:
        batch.drop_column("telegram_alerts")
