#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 14:34:23.097749
Revised: 2026/10/05 14:34:23.097749

ticket prices come from ticket pages only

Revision ID: 0006
Revises: 0005
Create Date: 2026-10-05 15:00:00.000000

The user can no longer type an entry price, so ``ticket_price.manual`` goes.
Typed prices are deleted; the next lookup reads those Regionals' ticket pages.
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "0006"
down_revision: str | None = "0005"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.execute("DELETE FROM ticket_price WHERE manual")
    with op.batch_alter_table("ticket_price") as batch:
        batch.drop_column("manual")


def downgrade() -> None:
    with op.batch_alter_table("ticket_price") as batch:
        batch.add_column(sa.Column("manual", sa.Boolean(), nullable=False, server_default=sa.false()))
