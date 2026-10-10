#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 00:12:51.840729
Revised: 2026/10/10 00:13:14.740185

product release alerts

Revision ID: 0010
Revises: 0009
Create Date: 2026-10-10 12:00:00.000000

Notifications can point at a product, so a release reminder and a release
day alert are each sent once per release date.
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "0010"
down_revision: str | None = "0009"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    with op.batch_alter_table("notification") as batch:
        batch.add_column(sa.Column("product_id", sa.Integer(), nullable=True))
        batch.create_foreign_key("fk_notification_product_id", "product", ["product_id"], ["id"], ondelete="SET NULL")
        batch.create_index("ix_notification_product_id", ["product_id"])


def downgrade() -> None:
    with op.batch_alter_table("notification") as batch:
        batch.drop_index("ix_notification_product_id")
        batch.drop_constraint("fk_notification_product_id", type_="foreignkey")
        batch.drop_column("product_id")
