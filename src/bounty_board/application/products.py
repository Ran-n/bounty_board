#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 14:51:27.787341
Revised: 2026/11/02 08:41:00.778758

Use case: keep the official product list up to date, alert about new
products and changed release dates or prices, and serve the list to the UI.

The first read stores the whole list quietly: every product already out
would otherwise arrive as an alert, and none of them would be news. After
that, a product seen for the first time alerts and shows as NEW only when it
is an announcement (``domain.products.is_announcement``): the paged list
skips a few products on any one read, so an old product turning up late is
stored quietly instead.

A product's own page (more pictures, contents, notes) is read when the user
opens the product, and kept for the session; it is never stored.

Release reminders (a set number of days before) and release day alerts are
clock-driven (``due``), sent once per release date like the tournament ones. A release day alert is still sent
up to ``RELEASE_GRACE_DAYS`` late when the PC was off that day (not for products first listed after release).
"""

import datetime as dt
import logging
import threading
from dataclasses import dataclass, field

from bounty_board.application.board import Recency
from bounty_board.application.clock import Clock, local_date
from bounty_board.application.failures import Source, failure_text
from bounty_board.application.ports.products import ProductSource
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.application.timed_alerts import sent_since_change
from bounty_board.domain import alerts
from bounty_board.domain.alerts import Alert, AlertKind
from bounty_board.domain.events import FieldChange
from bounty_board.domain.products import Product, ProductDetails, diff_products, is_announcement, release_alert_due
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.application.products")


@dataclass(frozen=True, slots=True)
class ProductUpdate:
    alerts: list[Alert] = field(default_factory=list)
    found: int = 0
    problem: str = ""


@dataclass(frozen=True, slots=True)
class ProductView(Recency):
    id: int
    product: Product
    first_seen: dt.datetime
    last_changed_at: dt.datetime | None
    announced: bool
    """It was news when first seen (so it can be NEW)."""

    def is_new(self, now: dt.datetime) -> bool:
        return self.announced and Recency.is_new(self, now)


class Products:
    def __init__(
        self, uow: UnitOfWorkFactory, source: ProductSource, settings: SettingsRepository, clock: Clock
    ) -> None:
        self._uow = uow
        self._source = source
        self._settings = settings
        self._clock = clock
        self.problem = ""
        """Why the latest read failed; empty once one succeeds."""
        self._details: dict[str, ProductDetails] = {}
        self._details_lock = threading.Lock()

    def update(self) -> ProductUpdate:
        now = self._clock()
        try:
            fetched = self._source.fetch_products()
        except SourceError as ex:
            logger.warning("product list could not be read: %s", ex)
            self.problem = failure_text(ex, Source.OFFICIAL_SITE)
            return ProductUpdate(problem=t("failure.products", error=self.problem))
        self.problem = ""
        with self._uow() as uow:
            stored, previous = uow.products.stored(), uow.products.last_read()
            diff = diff_products(stored, fetched)
            news = (
                []
                if previous is None
                else [p for p in diff.added if is_announcement(p, local_date(previous), local_date(now))]
            )
            uow.products.apply_diff(diff, now, {p.key for p in news})
        found = len(diff.added) + len(diff.matched)
        logger.info(
            "products: %d listed (%d first seen, %d of them news; %d changed)",
            found,
            len(diff.added),
            len(news),
            len(diff.changed),
        )
        if previous is None:
            logger.info("first read of the product list: %d stored without alerts", len(diff.added))
            return ProductUpdate(found=found)
        settings = self._settings.current
        sent: list[Alert] = []
        if settings.alerts.new_products:
            sent += [alerts.new_product(p) for p in news]
        if settings.alerts.changes:
            sent += [alerts.product_changed(m.value, m.changes) for m in diff.changed]
        return ProductUpdate(sent, found)

    def due(self) -> list[Alert]:
        """Release reminders and release day alerts that are due now, each sent once per release date."""
        settings = self._settings.current
        if not settings.alerts.product_releases:
            return []
        today = local_date(self._clock())
        due: list[Alert] = []
        with self._uow() as uow:
            for tracked in uow.products.tracked():
                product = tracked.product
                if product.release_date is None:
                    continue
                days_left = (product.release_date - today).days
                if release_alert_due(product.release_date, today, local_date(tracked.first_seen)):
                    kind, alert = AlertKind.PRODUCT_RELEASED, alerts.product_released(tracked.id, product)
                elif 0 < days_left <= settings.release_remind_days_before:
                    kind = AlertKind.PRODUCT_RELEASE_SOON
                    alert = alerts.product_release_soon(tracked.id, product, days_left)
                else:
                    continue
                if not sent_since_change(
                    uow.notifications.sent_for_product, uow.products.last_change, kind, tracked.id, "release_date"
                ):
                    due.append(alert)
        if due:
            logger.info("%d product release alert(s) due", len(due))
        return due

    def listing(self) -> list[ProductView]:
        with self._uow() as uow:
            tracked = uow.products.tracked()
        return [ProductView(p.id, p.product, p.first_seen, p.last_changed_at, p.announced) for p in tracked]

    def details(self, link: str) -> ProductDetails:
        """What the product's page says beyond the list, read once per session (may block on the network).

        Raises ``SourceError`` when the page can't be read; a failed read is tried again next time.
        """
        with self._details_lock:
            known = self._details.get(link)
        if known is not None:
            return known
        try:
            found = self._source.fetch_details(link)
        except SourceError as ex:
            logger.warning("product page %s could not be read: %s", link, ex)
            raise
        with self._details_lock:
            self._details[link] = found
        return found

    def known_details(self, link: str) -> ProductDetails | None:
        """The page's details when already read this session, without reading it."""
        with self._details_lock:
            return self._details.get(link)

    def page_pictures(self) -> list[str]:
        """Every picture on the product pages read this session."""
        with self._details_lock:
            return [url for details in self._details.values() for url in details.pictures]

    def last_read(self) -> dt.datetime | None:
        """When the list was last read successfully (``None`` before the first)."""
        with self._uow() as uow:
            return uow.products.last_read()

    def changes(self, product_id: int) -> list[tuple[dt.datetime, FieldChange]]:
        with self._uow() as uow:
            return uow.products.changes(product_id)
