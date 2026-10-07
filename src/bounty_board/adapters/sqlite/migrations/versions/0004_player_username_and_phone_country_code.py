#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:46:27.770507
Revised: 2026/10/05 14:30:45.930183

player username and phone country code

Revision ID: 0004
Revises: 0003
Create Date: 2026-10-05 12:00:00.000000

Existing players get both fields empty.
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "0004"
down_revision: str | None = "0003"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    with op.batch_alter_table("player") as batch:
        batch.add_column(sa.Column("username", sa.String(), nullable=False, server_default=""))
        batch.add_column(sa.Column("phone_country_code", sa.String(), nullable=False, server_default=""))


def downgrade() -> None:
    with op.batch_alter_table("player") as batch:
        batch.drop_column("phone_country_code")
        batch.drop_column("username")
