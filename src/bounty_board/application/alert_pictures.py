#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 23:07:12.703940
Revised: 2026/10/27 23:07:25.211602

Use case: give alerts about a tournament page a picture, its best prize
(``prizes.cover``), so a channel that shows pictures (Telegram) has one for
them as it has for products. Alerts that already have one, or aren't about a
page or a tournament, are left as they are.
"""

from dataclasses import replace

from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.domain.alerts import Alert
from bounty_board.domain.prizes import cover


class AlertPictures:
    def __init__(self, uow: UnitOfWorkFactory) -> None:
        self._uow = uow

    def add(self, alerts: list[Alert]) -> list[Alert]:
        if all(a.image or (a.page_url is None and a.regional_id is None) for a in alerts):
            return alerts
        with self._uow() as uow:
            tables, galleries = uow.prizes.all(), uow.prizes.pictures()
            pages = {t.id: t.regional.page_url for t in uow.events.regionals()}
        covers = {url: cover(tables.get(url, ()), gallery) for url, gallery in galleries.items()}
        return [a if a.image else replace(a, image=covers.get(_page(a, pages) or "", "")) for a in alerts]


def _page(alert: Alert, pages: dict[int, str]) -> str | None:
    """The tournament page the alert is about, if any."""
    return alert.page_url or (pages.get(alert.regional_id) if alert.regional_id is not None else None)
