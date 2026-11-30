#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 14:51:28.129147
Revised: 2026/11/15 21:50:47.696279

Products tab: the official product list as same-size tiles (picture, badges
on one line, title on two at most, release date, price), in one of two
orders: coming soon (not out yet, soonest first and undated last; then out
now, newest first) or recently announced (news, the newest first seen first,
then the rest in the order they were stored in: the site's own order on the
first read, then products a later read found that were not news, such as old
ones the earlier reads missed). Products announced since the list was first read are NEW; a
changed release date, price, category or title shows as CHANGED.

Clicking a tile opens that product's page in the tab (``product_page``),
whose details and extra pictures are read from the product's own page on a
background thread the first time it is opened (its pictures are saved then);
the arrow comes back. Pictures show from their saved copy when there is one
(``ProductPictures``), so they work offline.

The order, search, categories, "Upcoming only" and the open product are
remembered between runs. **Check products** reads the list on its own; the
line under the filters says when it was last read, or why that failed.
"""

import datetime as dt
import logging
from dataclasses import dataclass

import flet as ft

from bounty_board.application.clock import local_date
from bounty_board.application.failures import Source, failure_text
from bounty_board.application.ports.site import SourceError
from bounty_board.application.products import ProductView
from bounty_board.application.services import AppServices
from bounty_board.domain.events import FieldChange
from bounty_board.domain.preferences import Settings
from bounty_board.domain.products import PRODUCT_CATEGORIES, category_label
from bounty_board.domain.view_state import PRODUCT_ORDERS
from bounty_board.i18n import t, tn
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui
from bounty_board.ui.formatting import relative_time, shorten
from bounty_board.ui.loader import ViewLoader
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.chip_filter import ChipFilter
from bounty_board.ui.views.list_controls import OrderButton, search_field
from bounty_board.ui.views.product_page import (
    ProductPageContext,
    pictures_of,
    product_badges,
    product_page,
    release_text,
)

DETAILS_THREAD = "bounty-board-product-page"
PICTURES_THREAD = "bounty-board-product-pictures"
ARROWS = {"Arrow Left": -1, "Arrow Right": 1}
"""Keys that go round an open product's pictures, and which way."""

logger = logging.getLogger("bounty_board.ui.views.products")

STATUS_LENGTH = 160
"""Characters of a failed read's reason the status line shows."""
PICTURE_HEIGHT = 220
TITLE_HEIGHT = 40
"""Two lines of title."""
ORDER_ICONS = {"coming_soon": ft.Icons.EVENT_OUTLINED, "announced": ft.Icons.NEW_RELEASES_OUTLINED}
TILE_HEIGHT = 360
"""Every product tile is this tall, whatever its title or badges."""


@dataclass(frozen=True)
class _Products:
    """What the tab shows, read from the database: the products, when the site was last read, and the change history
    of the product open at the time of the read."""

    listing: list[ProductView]
    last_read: dt.datetime | None
    history_of: int | None
    history: list[tuple[dt.datetime, FieldChange]]


class ProductsView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._products: list[ProductView] = []
        self._last_read: dt.datetime | None = None
        self._history: list[tuple[dt.datetime, FieldChange]] = []
        self._history_of: int | None = None
        """The product ``_history`` belongs to: a page shows no history until its own is read."""
        self._loader = ViewLoader(page, "the products", self._read, self._show)
        self._cards: CardCache[ft.Control] = CardCache()
        self._grids: dict[str, ft.ResponsiveRow] = {}
        """One grid per group, kept between renders: under a new grid every tile would be sent to the window again."""
        saved = services.settings.current.view.products
        self._open: int | None = saved.open_product
        self._picked = saved.picked_picture
        """The picture shown big on the open product's page."""
        self._zoomed = False
        """Whether the open product's picture shown big is enlarged in place (not remembered between runs)."""
        self._loading: set[str] = set()
        self._failed: dict[str, str] = {}
        """Why a product page couldn't be read, by link (tried again when the product is opened again)."""
        self._search = search_field(t("products.search"), saved.query, self._changed, self._save)
        self._order = OrderButton("products", PRODUCT_ORDERS, ORDER_ICONS, saved.order, self._order_changed)
        self._upcoming = ft.Switch(
            label=t("products.upcoming_only"), value=saved.upcoming_only, on_change=self._toggled
        )
        self._categories = ChipFilter(saved.categories, self._filtered, category_label)
        self._count = ft.Text(size=12, color=tk.MUTED)
        self._status = ft.Text(size=12, color=tk.MUTED)
        self._spinner = ft.ProgressRing(width=14, height=14, stroke_width=2, visible=False)
        self._check = ft.FilledTonalButton(
            t("products.check"),
            icon=ft.Icons.REFRESH,
            tooltip=t("products.check_tip"),
            on_click=lambda _: self.check_now(),
        )
        self._filters = ft.Column(
            [
                ft.Row([self._search, self._order.control, self._upcoming, self._check]),
                # The chips wrap inside their own row; an expanding child in a wrapping row can't be laid out.
                ft.Row([ft.Container(self._categories.control, expand=True), self._count]),
                ft.Row([self._spinner, self._status], spacing=6),
            ],
            spacing=10,
        )
        self._list = ft.Column(spacing=10, controls=[tk.loading_state()])
        self.control = ft.Column(
            [self._filters, ft.Column([self._list], scroll=ft.ScrollMode.AUTO, expand=True)],
            expand=True,
            spacing=10,
        )

    def check_now(self) -> None:
        self._s.scheduler.checking_products = True  # first: a check that ends at once must have the last word
        self._s.scheduler.trigger_products_check()
        self._show_status()
        self._page.update()

    def refresh(self) -> None:
        """Read the products again on a worker; the list keeps what it shows until they arrive."""
        self._show_status()
        self._loader.request(self._open)

    def _read(self, open_id: int | None) -> _Products:
        products = self._s.products
        history = products.changes(open_id) if open_id is not None else []
        return _Products(products.listing(), products.last_read(), open_id, history)

    def _show(self, data: _Products) -> None:
        self._products, self._last_read = data.listing, data.last_read
        self._history, self._history_of = data.history, data.history_of
        present = {v.product.category for v in self._products}
        known = [c for c in PRODUCT_CATEGORIES if c in present]
        self._categories.set_options(known + sorted(present - set(PRODUCT_CATEGORIES)))
        self._show_status()
        self._render()
        self._page.update()

    def open_product(self, product_id: int | None) -> None:
        """Show a product's page (``None``: back to the list)."""
        if product_id != self._open:
            self._picked = ""
        self._open = product_id
        self._zoomed = False
        opened = self._opened()
        if opened is not None:
            self._failed.pop(opened.product.link, None)  # a page that failed before is tried again
        self._save()
        self._changed(None)
        self.refresh()  # the page's change history is read for it

    def _order_changed(self) -> None:
        self._save()
        self._changed(None)

    def visible(self, today: dt.date) -> list[tuple[str, list[ProductView]]]:
        """The products shown, as titled groups in the order picked."""
        needle = (self._search.value or "").strip().casefold()
        picked = self._categories.selected
        shown = [
            v
            for v in self._products
            if v.product.category in picked
            and (not self._upcoming.value or v.product.is_upcoming(today))
            and (not needle or needle in _searchable(v).casefold())
        ]
        if self._order.order == "announced":
            # Only news ranks by when it was first seen: an old product a later read found was merely missed before.
            newest = sorted(
                shown, key=lambda v: (not v.announced, -v.first_seen.timestamp() if v.announced else 0, v.id)
            )
            return [(t("products.recently_announced"), newest)]
        coming = sorted(
            (v for v in shown if v.product.is_upcoming(today)),
            key=lambda v: (v.product.release_date is None, v.product.release_date or dt.date.max, v.id),
        )
        out = sorted(
            (v for v in shown if not v.product.is_upcoming(today)),
            key=lambda v: (v.product.release_date or dt.date.min, v.id),
            reverse=True,
        )
        return [(t("products.coming_soon"), coming), (t("products.out_now"), out)]

    def _opened(self) -> ProductView | None:
        return next((v for v in self._products if v.id == self._open), None)

    def _render(self) -> None:
        if not self._loader.loaded:  # the loading state stays until the first read is shown
            return
        now = self._s.board.now()
        today = local_date(now)
        opened = self._opened()
        if self._open is not None and opened is None and self._products:
            self._open = None  # no longer listed: back to the list
        self._filters.visible = opened is None
        if opened is not None:
            self._list.controls = [self._product_page(opened, now, today)]
            return
        groups = self.visible(today)
        total, shown = len(self._products), sum(len(group) for _, group in groups)
        self._count.value = (
            tn("count.products", total)
            if shown == total
            else t("count.of", shown=shown, total=tn("count.products", total))
        )
        if not shown:
            text = t("products.empty") if not self._products else t("products.no_match")
            # In a ResponsiveRow, as on the other tabs, so it is centred across the full width.
            self._list.controls = [
                ft.ResponsiveRow([ft.Container(tk.empty_state(text, ft.Icons.INVENTORY_2_OUTLINED), col=12)])
            ]
            return
        controls: list[ft.Control] = []
        for title, group in groups:
            if group:
                grid = self._grids.setdefault(title, ft.ResponsiveRow(spacing=10, run_spacing=10))
                grid.controls = [self._cached(v, now, today) for v in group]
                controls += [tk.section_title(f"{title} · {len(group)}"), grid]
        self._list.controls = controls
        self._cards.done()

    def _product_page(self, v: ProductView, now: dt.datetime, today: dt.date) -> ft.Control:
        link = v.product.link
        details = self._s.products.known_details(link)
        if details is None and link not in self._failed and link not in self._loading:
            self._read_details(v.id, link)
        ctx = ProductPageContext(
            view=v,
            now=now,
            today=today,
            details=details,
            problem=self._failed.get(link, ""),
            history=self._history if self._history_of == v.id else [],
            picked=self._picked,
            image=self._s.product_pictures.image,
            back=lambda: self.open_product(None),
            pick=self._pick,
            step=self._step,
            zoomed=self._zoomed,
            set_zoom=self._set_zoom,
            browsers=self._s.browsers,
        )
        return product_page(self._page, ctx)

    def _read_details(self, product_id: int, link: str) -> None:
        self._loading.add(link)
        run_off_ui(
            self._page,
            DETAILS_THREAD,
            lambda: self._s.products.details(link).pictures,
            lambda pictures, error: self._details_read(product_id, link, pictures or (), error),
            expected=(SourceError,),
            label=f"product page {link}",
        )

    def _details_read(self, product_id: int, link: str, pictures: tuple[str, ...], error: Exception | None) -> None:
        """On the page's loop: show the page read, or why it could not be; then save its pictures (a thread of
        their own: shown from the site now, from the copy next time)."""
        self._loading.discard(link)
        if error is not None:
            self._failed[link] = failure_text(error, Source.OFFICIAL_SITE)
        if self._open == product_id:
            self._render()
            self._page.update()
        if error is None:
            run_off_ui(
                self._page,
                PICTURES_THREAD,
                lambda: self._s.product_pictures.save(pictures),
                lambda _result, _error: None,
                label=f"saving the pictures of product page {link}",
            )

    def _pick(self, url: str) -> None:
        self._picked = url
        self._save()
        self._changed(None)

    def _pictures(self) -> tuple[str, ...]:
        """The open product's pictures; none on the list."""
        opened = self._opened()
        if opened is None:
            return ()
        return pictures_of(opened, self._s.products.known_details(opened.product.link))

    def _step(self, by: int) -> bool:
        """Show the open product's picture ``by`` places on, going round; whether there was another to show."""
        pictures = self._pictures()
        if len(pictures) < 2:
            return False
        at = pictures.index(self._picked) if self._picked in pictures else 0
        self._pick(pictures[(at + by) % len(pictures)])
        return True

    def _set_zoom(self, on: bool) -> None:
        """Enlarge the picture shown big on the open product's page in place, or make it small again."""
        if self._opened() is None:  # a click on a page that has been closed since
            return
        self._zoomed = on
        self._changed(None)

    def on_key(self, e: ft.KeyboardEvent) -> bool:
        """Left and Right go round the open product's pictures (the enlarged one too); whether the key was taken.
        Taken only with no Ctrl, Alt, Shift or Meta held, so no shortcut is lost."""
        by = ARROWS.get(e.key)
        if by is None or e.ctrl or e.alt or e.shift or e.meta:
            return False
        return self._step(by)

    def _show_status(self) -> None:
        scheduler, products = self._s.scheduler, self._s.products
        reading = scheduler.checking or scheduler.checking_products
        self._spinner.visible = reading
        self._check.disabled = reading
        self._status.color = tk.MUTED
        if reading:
            self._status.value = t("products.checking")
            return
        if products.problem:
            self._status.value = t("products.read_failed", error=shorten(products.problem, STATUS_LENGTH))
            self._status.color = tk.color("danger")
        elif not self._loader.loaded:
            self._status.value = ""
        elif self._last_read is None:
            self._status.value = t("products.never_read")
        else:
            self._status.value = t("products.last_read", ago=relative_time(self._last_read, self._s.board.now()))

    def _cached(self, v: ProductView, now: dt.datetime, today: dt.date) -> ft.Control:
        saved = bool(v.product.image) and self._s.product_pictures.has(v.product.image)
        key = (v, themes.active(), today, v.is_new(now), v.is_changed(now), saved)
        return self._cards.get(key, lambda: self._tile(v, now, today))

    def _tile(self, v: ProductView, now: dt.datetime, today: dt.date) -> ft.OutlinedButton:
        """One tile, the same size for every product; a click opens the product's page."""
        p = v.product
        return tk.plain_button(
            ft.Column(
                [
                    _picture(
                        self._s.product_pictures.image(p.image) if p.image else "",
                        t("picture.product_of", name=p.title),
                    ),
                    ft.Row(product_badges(v, now, today), spacing=6, scroll=ft.ScrollMode.HIDDEN),
                    ft.Container(
                        ft.Text(
                            p.title, weight=ft.FontWeight.W_600, size=14, max_lines=2, overflow=ft.TextOverflow.ELLIPSIS
                        ),
                        height=TITLE_HEIGHT,
                    ),
                    _line(release_text(p.release_date, today), tk.MUTED),
                    _line(p.price or t("products.no_price"), None if p.price else tk.MUTED),
                ],
                spacing=6,
            ),
            lambda _: self.open_product(v.id),
            p.title,
            bgcolor=ft.Colors.SURFACE_CONTAINER_LOW,
            side=tk.CARD_EDGE,
            radius=12,
            padding=12,
            col={"xs": 12, "sm": 6, "lg": 4, "xl": 3},
            height=TILE_HEIGHT,
        )

    def save_into(self, s: Settings) -> None:
        s.view.products.query = self._search.value or ""
        s.view.products.upcoming_only = bool(self._upcoming.value)
        s.view.products.categories = self._categories.saved
        s.view.products.order = self._order.order
        s.view.products.open_product = self._open
        s.view.products.picked_picture = self._picked if self._open is not None else ""

    def _save(self) -> None:
        tk.save_settings(self._page, self._s.settings, self.save_into)

    def _filtered(self) -> None:
        self._save()
        self._changed(None)

    def _toggled(self, e) -> None:
        self._save()
        self._changed(e)

    def _changed(self, _) -> None:
        self._render()
        self._page.update()


def _picture(image: str, label: str) -> ft.Container:
    """``image``: the saved copy or the URL, ``label`` what it shows; empty when the product has no picture."""
    frame = {"height": PICTURE_HEIGHT, "bgcolor": ft.Colors.SURFACE_CONTAINER_HIGHEST, "border_radius": 8}
    if not image:
        return ft.Container(
            ft.Icon(ft.Icons.INVENTORY_2_OUTLINED, size=48, color=tk.MUTED), alignment=ft.Alignment.CENTER, **frame
        )
    return ft.Container(
        ft.Image(src=image, fit=ft.BoxFit.CONTAIN, border_radius=8, semantics_label=label),
        alignment=ft.Alignment.CENTER,
        padding=8,
        **frame,
    )


def _line(text: str, color: str | None) -> ft.Text:
    """One line of a tile; longer text is cut with an ellipsis so every tile stays the same height."""
    return ft.Text(text, size=13, color=color, max_lines=1, overflow=ft.TextOverflow.ELLIPSIS)


def _searchable(v: ProductView) -> str:
    p = v.product
    return " ".join([p.title, category_label(p.category), p.price, *p.tags])
