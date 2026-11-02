#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 14:30:45.366797
Revised: 2026/11/02 08:40:58.912610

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

revision: str = "0005"
down_revision: str | None = "0004"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None

MAIN_COUNTRY = {
    1: "US", 7: "RU", 39: "IT", 44: "GB", 47: "NO", 61: "AU", 212: "MA", 262: "RE", 358: "FI", 590: "GP", 599: "CW",
}  # fmt: skip
"""Country used for a dialling code that several countries share."""
COUNTRY_DIALS: tuple[tuple[str, int], ...] = (
    ("AF", 93), ("AL", 355), ("DZ", 213), ("AS", 1), ("AD", 376), ("AO", 244), ("AI", 1), ("AG", 1), ("AR", 54),
    ("AM", 374), ("AW", 297), ("AU", 61), ("AT", 43), ("AZ", 994), ("BS", 1), ("BH", 973), ("BD", 880), ("BB", 1),
    ("BY", 375), ("BE", 32), ("BZ", 501), ("BJ", 229), ("BM", 1), ("BT", 975), ("BO", 591), ("BA", 387),
    ("BW", 267), ("BR", 55), ("IO", 246), ("VG", 1), ("BN", 673), ("BG", 359), ("BF", 226), ("BI", 257),
    ("KH", 855), ("CM", 237), ("CA", 1), ("CV", 238), ("BQ", 599), ("KY", 1), ("CF", 236), ("TD", 235), ("CL", 56),
    ("CN", 86), ("CX", 61), ("CC", 61), ("CO", 57), ("KM", 269), ("CK", 682), ("CR", 506), ("HR", 385), ("CU", 53),
    ("CW", 599), ("CY", 357), ("CZ", 420), ("CI", 225), ("CD", 243), ("DK", 45), ("DJ", 253), ("DM", 1), ("DO", 1),
    ("EC", 593), ("EG", 20), ("SV", 503), ("GQ", 240), ("ER", 291), ("EE", 372), ("SZ", 268), ("ET", 251),
    ("FK", 500), ("FO", 298), ("FJ", 679), ("FI", 358), ("FR", 33), ("GF", 594), ("PF", 689), ("GA", 241),
    ("GM", 220), ("GE", 995), ("DE", 49), ("GH", 233), ("GI", 350), ("GR", 30), ("GL", 299), ("GD", 1),
    ("GP", 590), ("GU", 1), ("GT", 502), ("GG", 44), ("GN", 224), ("GW", 245), ("GY", 592), ("HT", 509),
    ("HN", 504), ("HK", 852), ("HU", 36), ("IS", 354), ("IN", 91), ("ID", 62), ("IR", 98), ("IQ", 964),
    ("IE", 353), ("IM", 44), ("IL", 972), ("IT", 39), ("JM", 1), ("JP", 81), ("JE", 44), ("JO", 962), ("KZ", 7),
    ("KE", 254), ("KI", 686), ("XK", 383), ("KW", 965), ("KG", 996), ("LA", 856), ("LV", 371), ("LB", 961),
    ("LS", 266), ("LR", 231), ("LY", 218), ("LI", 423), ("LT", 370), ("LU", 352), ("MO", 853), ("MG", 261),
    ("MW", 265), ("MY", 60), ("MV", 960), ("ML", 223), ("MT", 356), ("MH", 692), ("MQ", 596), ("MR", 222),
    ("MU", 230), ("YT", 262), ("MX", 52), ("FM", 691), ("MD", 373), ("MC", 377), ("MN", 976), ("ME", 382),
    ("MS", 1), ("MA", 212), ("MZ", 258), ("MM", 95), ("NA", 264), ("NR", 674), ("NP", 977), ("NL", 31),
    ("NC", 687), ("NZ", 64), ("NI", 505), ("NE", 227), ("NG", 234), ("NU", 683), ("NF", 672), ("KP", 850),
    ("MK", 389), ("MP", 1), ("NO", 47), ("OM", 968), ("PK", 92), ("PW", 680), ("PS", 970), ("PA", 507),
    ("PG", 675), ("PY", 595), ("PE", 51), ("PH", 63), ("PL", 48), ("PT", 351), ("PR", 1), ("QA", 974), ("CG", 242),
    ("RO", 40), ("RU", 7), ("RW", 250), ("RE", 262), ("BL", 590), ("SH", 290), ("KN", 1), ("LC", 1), ("MF", 590),
    ("PM", 508), ("VC", 1), ("WS", 685), ("SM", 378), ("SA", 966), ("SN", 221), ("RS", 381), ("SC", 248),
    ("SL", 232), ("SG", 65), ("SX", 1), ("SK", 421), ("SI", 386), ("SB", 677), ("SO", 252), ("ZA", 27), ("KR", 82),
    ("SS", 211), ("ES", 34), ("LK", 94), ("SD", 249), ("SR", 597), ("SJ", 47), ("SE", 46), ("CH", 41), ("SY", 963),
    ("ST", 239), ("TW", 886), ("TJ", 992), ("TZ", 255), ("TH", 66), ("TL", 670), ("TG", 228), ("TK", 690),
    ("TO", 676), ("TT", 1), ("TN", 216), ("TR", 90), ("TM", 993), ("TC", 1), ("TV", 688), ("UG", 256), ("UA", 380),
    ("AE", 971), ("GB", 44), ("US", 1), ("VI", 1), ("UY", 598), ("UZ", 998), ("VU", 678), ("VA", 39), ("VE", 58),
    ("VN", 84), ("WF", 681), ("EH", 212), ("YE", 967), ("ZM", 260), ("ZW", 263), ("AX", 358),
)  # fmt: skip
"""(ISO country, dialling code) as the app's phone country list had them when this migration was written; frozen
here so a later change to that list never changes what upgrading an old database does."""


def country_for(dial_code: str) -> str:
    digits = dial_code.strip().removeprefix("+")
    if not digits.isdigit():
        return ""
    dial = int(digits)
    matches = [code for code, dialling in COUNTRY_DIALS if dialling == dial]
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
    by_code = {code: f"+{dial}" for code, dial in COUNTRY_DIALS}
    for row in bind.execute(sa.select(player.c.id, player.c.phone_country)).all():
        bind.execute(
            player.update().where(player.c.id == row.id).values(phone_country_code=by_code.get(row.phone_country, ""))
        )
    with op.batch_alter_table("player") as batch:
        batch.drop_column("phone_country")
