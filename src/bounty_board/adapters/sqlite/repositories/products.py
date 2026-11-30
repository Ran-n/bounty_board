#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 14:51:27.993343
Revised: 2026/11/15 00:17:37.784172

Persistence for the official product list, its shop tags and change history.
"""

import datetime as dt
from collections.abc import Collection

from sqlalchemy import delete, func, select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import ProductChangeRow, ProductRow, ProductTagRow
from bounty_board.domain.diff import Diff
from bounty_board.domain.events import FieldChange
from bounty_board.domain.products import Product, StoredProduct, TrackedProduct


class SqlProductStore:
    def __init__(self, session: Session) -> None:
        self._s = session

    def stored(self) -> list[StoredProduct]:
        tags = self._tags()
        rows = self._s.scalars(select(ProductRow).order_by(ProductRow.id))
        return [StoredProduct(r.id, _product(r, tags.get(r.id, ()))) for r in rows]

    def apply_diff(
        self, diff: Diff[int, Product], now: dt.datetime, announced: Collection[tuple[str, str]] = ()
    ) -> None:
        for product in diff.added:
            row = ProductRow(**_values(product), announced=product.key in announced, first_seen=now, last_seen=now)
            self._s.add(row)
            self._s.flush()
            self._put_tags(row.id, product.tags)
        stored_tags = self._tags() if diff.matched else {}
        for match in diff.matched:
            row = self._s.get_one(ProductRow, match.key)
            for name, value in _values(match.value).items():
                setattr(row, name, value)
            row.last_seen = now
            if stored_tags.get(match.key, ()) != _unique(match.value.tags):  # most products keep theirs
                self._s.execute(delete(ProductTagRow).where(ProductTagRow.product_id == match.key))
                self._put_tags(match.key, match.value.tags)
            self._s.add_all(
                ProductChangeRow(product_id=match.key, field=c.field, old_value=c.old, new_value=c.new, detected_at=now)
                for c in match.changes
            )
        self._s.flush()

    def tracked(self) -> list[TrackedProduct]:
        changed = (
            select(ProductChangeRow.product_id, func.max(ProductChangeRow.detected_at).label("at"))
            .group_by(ProductChangeRow.product_id)
            .subquery()
        )
        tags = self._tags()
        rows = self._s.execute(
            select(ProductRow, changed.c.at)
            .outerjoin(changed, changed.c.product_id == ProductRow.id)
            .order_by(ProductRow.id)
        )
        return [TrackedProduct(r.id, _product(r, tags.get(r.id, ())), r.first_seen, at, r.announced) for r, at in rows]

    def last_read(self) -> dt.datetime | None:
        return self._s.scalar(select(func.max(ProductRow.last_seen)))

    def last_change(self, product_id: int, field: str) -> dt.datetime | None:
        return self._s.scalar(
            select(func.max(ProductChangeRow.detected_at)).where(
                ProductChangeRow.product_id == product_id, ProductChangeRow.field == field
            )
        )

    def changes(self, product_id: int) -> list[tuple[dt.datetime, FieldChange]]:
        rows = self._s.scalars(
            select(ProductChangeRow)
            .where(ProductChangeRow.product_id == product_id)
            .order_by(ProductChangeRow.detected_at.desc(), ProductChangeRow.id.desc())
        )
        return [(r.detected_at, FieldChange(r.field, r.old_value, r.new_value)) for r in rows]

    def _tags(self) -> dict[int, tuple[str, ...]]:
        found: dict[int, list[str]] = {}
        for row in self._s.scalars(select(ProductTagRow).order_by(ProductTagRow.product_id, ProductTagRow.position)):
            found.setdefault(row.product_id, []).append(row.tag)
        return {product_id: tuple(tags) for product_id, tags in found.items()}

    def _put_tags(self, product_id: int, tags: tuple[str, ...]) -> None:
        self._s.add_all(
            ProductTagRow(product_id=product_id, position=i, tag=tag) for i, tag in enumerate(_unique(tags))
        )


def _unique(tags: tuple[str, ...]) -> tuple[str, ...]:
    """The tags as stored: each once, in the order first met."""
    return tuple(dict.fromkeys(tags))


def _product(row: ProductRow, tags: tuple[str, ...]) -> Product:
    return Product(
        link=row.link,
        title=row.title,
        category=row.category,
        release_date=row.release_date,
        price=row.price,
        image=row.image,
        tags=tags,
    )


def _values(product: Product) -> dict[str, object]:
    return {
        "link": product.link,
        "title": product.title,
        "category": product.category,
        "release_date": product.release_date,
        "price": product.price,
        "image": product.image,
    }
