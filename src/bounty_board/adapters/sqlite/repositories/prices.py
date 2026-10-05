#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:45.923617
Revised: 2026/10/05 11:14:46.815393

Ticket prices per Regional, read from ticket pages or typed by the user.
"""

from sqlalchemy import delete, select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import TicketPriceRow
from bounty_board.domain.pricing import Money, TicketPrice


class SqlTicketPriceStore:
    def __init__(self, session: Session) -> None:
        self._s = session

    def all(self) -> dict[int, TicketPrice]:
        return {r.regional_id: _price(r) for r in self._s.scalars(select(TicketPriceRow))}

    def put(self, regional_id: int, price: TicketPrice) -> None:
        self._s.merge(
            TicketPriceRow(
                regional_id=regional_id,
                amount_minor=price.money.amount_minor if price.money else None,
                currency=price.money.currency if price.money else None,
                manual=price.manual,
                checked_at=price.checked_at,
            )
        )

    def clear(self, regional_id: int) -> None:
        self._s.execute(delete(TicketPriceRow).where(TicketPriceRow.regional_id == regional_id))


def _price(row: TicketPriceRow) -> TicketPrice:
    money = Money(row.amount_minor, row.currency) if row.amount_minor is not None and row.currency else None
    return TicketPrice(money=money, manual=row.manual, checked_at=row.checked_at)
