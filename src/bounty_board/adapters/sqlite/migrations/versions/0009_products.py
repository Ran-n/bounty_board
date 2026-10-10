#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 14:51:28.061874
Revised: 2026/10/09 14:57:43.153747

the official product list

Revision ID: 0009
Revises: 0008
Create Date: 2026-10-09 15:00:00.000000

``product`` holds each product of the official list (our own ``id``; link
and title are unique together; ``announced`` = it was news when first seen),
``product_tag`` its shop tags in the site's order, and ``product_change`` the
changes seen to its title, category, release date and price.
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "0009"
down_revision: str | None = "0008"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_table(
        "product",
        sa.Column("id", sa.Integer(), primary_key=True),
        sa.Column("link", sa.String(), nullable=False),
        sa.Column("title", sa.String(), nullable=False),
        sa.Column("category", sa.String(), nullable=False),
        sa.Column("release_date", sa.Date(), nullable=True),
        sa.Column("price", sa.String(), nullable=False, server_default=""),
        sa.Column("image", sa.String(), nullable=False, server_default=""),
        sa.Column("announced", sa.Boolean(), nullable=False, server_default=sa.false()),
        sa.Column("first_seen", sa.DateTime(), nullable=False),
        sa.Column("last_seen", sa.DateTime(), nullable=False),
        sa.UniqueConstraint("link", "title", name="uq_product_link_title"),
    )
    op.create_table(
        "product_tag",
        sa.Column("product_id", sa.Integer(), sa.ForeignKey("product.id", ondelete="CASCADE"), primary_key=True),
        sa.Column("position", sa.Integer(), primary_key=True),
        sa.Column("tag", sa.String(), nullable=False),
        sa.UniqueConstraint("product_id", "tag", name="uq_product_tag"),
    )
    op.create_table(
        "product_change",
        sa.Column("id", sa.Integer(), primary_key=True),
        sa.Column("product_id", sa.Integer(), sa.ForeignKey("product.id", ondelete="CASCADE"), nullable=False),
        sa.Column("field", sa.String(), nullable=False),
        sa.Column("old_value", sa.Text(), nullable=False),
        sa.Column("new_value", sa.Text(), nullable=False),
        sa.Column("detected_at", sa.DateTime(), nullable=False),
    )
    op.create_index("ix_product_change_product_id", "product_change", ["product_id"])


def downgrade() -> None:
    op.drop_index("ix_product_change_product_id", table_name="product_change")
    op.drop_table("product_change")
    op.drop_table("product_tag")
    op.drop_table("product")
