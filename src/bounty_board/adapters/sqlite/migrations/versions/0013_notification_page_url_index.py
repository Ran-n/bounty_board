#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 16:26:29.632594
Revised: 2026/11/01 17:05:26.240624

notification page url index

Revision ID: 0013
Revises: 0012
Create Date: 2026-11-01 18:00:00.000000

The notification log is searched by event page (the reminders a page's
first-run summary already covered), and deleting a page sets its
notifications' page to NULL: both scanned the whole log without this index,
which the log's other references already had.
"""

from collections.abc import Sequence

from alembic import op

revision: str = "0013"
down_revision: str | None = "0012"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_index("ix_notification_page_url", "notification", ["page_url"])


def downgrade() -> None:
    op.drop_index("ix_notification_page_url", table_name="notification")
