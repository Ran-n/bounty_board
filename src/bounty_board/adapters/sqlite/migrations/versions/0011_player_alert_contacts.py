#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 19:06:20.234015
Revised: 2026/10/27 19:06:20.234015

player alert contacts

Revision ID: 0011
Revises: 0010
Create Date: 2026-10-27 12:00:00.000000

Each player can get the alerts about their own events: by email (their own
address, or another one) and on Telegram (a chat ID).
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "0011"
down_revision: str | None = "0010"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    with op.batch_alter_table("player") as batch:
        batch.add_column(sa.Column("email_alerts", sa.Boolean(), nullable=False, server_default=sa.false()))
        batch.add_column(sa.Column("alert_email", sa.String(), nullable=False, server_default=""))
        batch.add_column(sa.Column("telegram_chat_id", sa.String(), nullable=False, server_default=""))


def downgrade() -> None:
    with op.batch_alter_table("player") as batch:
        batch.drop_column("telegram_chat_id")
        batch.drop_column("alert_email")
        batch.drop_column("email_alerts")
