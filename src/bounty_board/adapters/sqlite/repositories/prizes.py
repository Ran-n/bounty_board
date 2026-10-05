#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:45.995624
Revised: 2026/10/05 11:14:46.954212

Prize tables and prize pictures per tournament page.
"""

from itertools import groupby

from sqlalchemy import delete, select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import PrizeItemRow, PrizePictureImageRow, PrizePictureRow, PrizeTierRow
from bounty_board.domain.prizes import PrizeGallery, PrizePicture, PrizeTable, PrizeTier


class SqlPrizeStore:
    def __init__(self, session: Session) -> None:
        self._s = session

    def all(self) -> dict[str, PrizeTable]:
        tiers = self._s.scalars(select(PrizeTierRow).order_by(PrizeTierRow.page_url, PrizeTierRow.position))
        items = self._s.scalars(
            select(PrizeItemRow).order_by(PrizeItemRow.page_url, PrizeItemRow.tier_position, PrizeItemRow.position)
        )
        by_tier: dict[tuple[str, int], list[str]] = {}
        for item in items:
            by_tier.setdefault((item.page_url, item.tier_position), []).append(item.text)
        return {
            url: tuple(PrizeTier(t.label, tuple(by_tier.get((url, t.position), ()))) for t in rows)
            for url, rows in groupby(tiers, key=lambda t: t.page_url)
        }

    def replace(self, page_url: str, table: PrizeTable) -> None:
        """Store ``table`` as the page's prizes, dropping whatever was there."""
        self._s.execute(delete(PrizeItemRow).where(PrizeItemRow.page_url == page_url))
        self._s.execute(delete(PrizeTierRow).where(PrizeTierRow.page_url == page_url))
        for position, tier in enumerate(table):
            self._s.add(PrizeTierRow(page_url=page_url, position=position, label=tier.label))
        self._s.flush()
        self._s.add_all(
            PrizeItemRow(page_url=page_url, tier_position=position, position=i, text=text)
            for position, tier in enumerate(table)
            for i, text in enumerate(tier.items)
        )
        self._s.flush()

    def pictures(self) -> dict[str, PrizeGallery]:
        pictures = self._s.scalars(select(PrizePictureRow).order_by(PrizePictureRow.page_url, PrizePictureRow.position))
        images = self._s.scalars(
            select(PrizePictureImageRow).order_by(
                PrizePictureImageRow.page_url, PrizePictureImageRow.picture_position, PrizePictureImageRow.position
            )
        )
        by_picture: dict[tuple[str, int], list[str]] = {}
        for image in images:
            by_picture.setdefault((image.page_url, image.picture_position), []).append(image.url)
        return {
            url: tuple(PrizePicture(p.caption, tuple(by_picture.get((url, p.position), ()))) for p in rows)
            for url, rows in groupby(pictures, key=lambda p: p.page_url)
        }

    def replace_pictures(self, page_url: str, gallery: PrizeGallery) -> None:
        """Store ``gallery`` as the page's prize pictures, dropping whatever was there."""
        self._s.execute(delete(PrizePictureImageRow).where(PrizePictureImageRow.page_url == page_url))
        self._s.execute(delete(PrizePictureRow).where(PrizePictureRow.page_url == page_url))
        for position, picture in enumerate(gallery):
            self._s.add(PrizePictureRow(page_url=page_url, position=position, caption=picture.caption))
        self._s.flush()
        self._s.add_all(
            PrizePictureImageRow(page_url=page_url, picture_position=position, position=i, url=url)
            for position, picture in enumerate(gallery)
            for i, url in enumerate(picture.urls)
        )
        self._s.flush()
