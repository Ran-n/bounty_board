#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 14:30:45.366797
Revised: 2026/10/05 14:30:45.366797

player phone country instead of its dialling code

Revision ID: 0005
Revises: 0004
Create Date: 2026-10-05 13:30:00.000000

The phone's country is picked from a flag list, so the player stores the ISO
country (``phone_country``) and the dialling code is derived from it: several
countries share one code (+1, +44, +7). Saved codes become their country; a
shared code becomes its main country (libphonenumber's choice), and one that
matches no country is dropped.
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

from bounty_board.domain.phone_countries import PHONE_COUNTRIES

revision: str = "0005"
down_revision: str | None = "0004"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None

MAIN_COUNTRY = {
    1: "US", 7: "RU", 39: "IT", 44: "GB", 47: "NO", 61: "AU", 212: "MA", 262: "RE", 358: "FI", 590: "GP", 599: "CW",
}  # fmt: skip
"""Country used for a dialling code that several countries share."""


def country_for(dial_code: str) -> str:
    digits = dial_code.strip().removeprefix("+")
    if not digits.isdigit():
        return ""
    dial = int(digits)
    matches = [c.code for c in PHONE_COUNTRIES if c.dial == dial]
    return MAIN_COUNTRY.get(dial, matches[0]) if matches else ""


def upgrade() -> None:
    op.add_column("player", sa.Column("phone_country", sa.String(), nullable=False, server_default=""))
    player = sa.table("player", sa.column("id"), sa.column("phone_country_code"), sa.column("phone_country"))
    bind = op.get_bind()
    for row in bind.execute(sa.select(player.c.id, player.c.phone_country_code)).all():
        bind.execute(
            player.update().where(player.c.id == row.id).values(phone_country=country_for(row.phone_country_code))
        )
    with op.batch_alter_table("player") as batch:
        batch.drop_column("phone_country_code")


def downgrade() -> None:
    op.add_column("player", sa.Column("phone_country_code", sa.String(), nullable=False, server_default=""))
    player = sa.table("player", sa.column("id"), sa.column("phone_country_code"), sa.column("phone_country"))
    bind = op.get_bind()
    by_code = {c.code: c.dial_code for c in PHONE_COUNTRIES}
    for row in bind.execute(sa.select(player.c.id, player.c.phone_country)).all():
        bind.execute(
            player.update().where(player.c.id == row.id).values(phone_country_code=by_code.get(row.phone_country, ""))
        )
    with op.batch_alter_table("player") as batch:
        batch.drop_column("phone_country")
