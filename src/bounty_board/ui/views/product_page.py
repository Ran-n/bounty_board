#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 15:48:40.948220
Revised: 2026/11/15 02:47:42.107005

One product's page on the Products tab, opened by clicking its tile: a big
picture with a thumbnail per picture on the product's own page (click one to
show it big, or go round them with the ‹ › on the big one or the arrow keys,
"2 / 5" under it; click the big one to enlarge it in place, full width, where
the same arrows and keys go on), and next to it the badges, release
date, price, the page's description and facts (contents, rarities...), its
fine print, **Product page** and the change history.

The product's own page is read when the product is opened (``Products.details``);
until it arrives the list's picture and facts show, with a note that the rest
is on its way, or why it couldn't be read.
"""

import datetime as dt
from collections.abc import Callable
from dataclasses import dataclass

import flet as ft

from bounty_board.application.browsers import Browsers
from bounty_board.application.products import ProductView
from bounty_board.domain.events import FieldChange
from bounty_board.domain.products import ProductDetails, category_label
from bounty_board.i18n import format_date, t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import countdown, local_stamp, shorten
from bounty_board.ui.picture_stage import ARROW_SIZE, enlarged_view, picture_arrow
from bounty_board.ui.views.event_bits import history_panel

PROBLEM_LENGTH = 200
"""Characters of a failed page read's reason shown under the product."""
BIG_PICTURE_HEIGHT = 420
THUMB = 64
COLUMNS: tuple[ft.ResponsiveNumber, ft.ResponsiveNumber] = ({"xs": 12, "md": 5}, {"xs": 12, "md": 7})
"""Grid width of the picture and of the details: side by side on a wide window, stacked on a narrow one."""
ENLARGED_COLUMNS: tuple[ft.ResponsiveNumber, ft.ResponsiveNumber] = ({"xs": 12}, {"xs": 12})
"""While the picture is enlarged it takes the page's full width, the details moving under it."""


@dataclass(frozen=True, slots=True)
class ProductPageContext:
    view: ProductView
    now: dt.datetime
    today: dt.date
    details: ProductDetails | None
    """The product page's details; ``None`` while being read or after a failure."""
    problem: str
    """Why the product page couldn't be read; empty otherwise."""
    history: list[tuple[dt.datetime, FieldChange]]
    picked: str
    """The picture shown big."""
    image: Callable[[str], str]
    """What to show for a picture URL: its saved copy when there is one, else the URL."""
    back: Callable[[], None]
    pick: Callable[[str], None]
    step: Callable[[int], bool]
    """Show the picture this many places on, going round; whether there was another to show."""
    zoomed: bool
    """Whether the picture shown big is enlarged in place."""
    set_zoom: Callable[[bool], None]
    """Enlarge (True) or make small again (False) the picture shown big."""
    browsers: Browsers
    """Where links and "Open in browser" go."""


def product_badges(v: ProductView, now: dt.datetime, today: dt.date) -> list[ft.Control]:
    """NEW, CHANGED, the countdown to release, the category and the shop tags, shared by tile and page."""
    p = v.product
    badges: list[ft.Control] = []
    if v.is_new(now):
        badges.append(tk.badge(t("badge.new"), "new", t("badge.first_seen", when=local_stamp(v.first_seen))))
    if v.is_changed(now) and v.last_changed_at is not None:
        badges.append(
            tk.badge(t("badge.changed"), "changed", t("badge.changed_at", when=local_stamp(v.last_changed_at)))
        )
    soon = countdown((p.release_date - today).days if p.release_date else None)
    if soon:
        badges.append(tk.badge(soon, "soon"))
    badges.append(tk.tag(category_label(p.category), t("products.category")))
    badges += [tk.badge(tag) for tag in p.tags]
    return badges


def release_text(release: dt.date | None, today: dt.date) -> str:
    if release is None:
        return t("products.no_release_date")
    key = "products.out_on" if release > today else "products.released_on"
    return t(key, date=format_date(release, "date"))


def pictures_of(v: ProductView, details: ProductDetails | None) -> tuple[str, ...]:
    """The pictures on the product's own page; the list's picture until it is read, or when it has none.

    The list keeps its own copy of the box shot under another address, so showing both would show it twice.
    """
    if details and details.pictures:
        return details.pictures
    return (v.product.image,) if v.product.image else ()


def product_page(page: ft.Page, ctx: ProductPageContext) -> ft.Control:
    p = ctx.view.product
    header = ft.Row(
        [
            ft.IconButton(ft.Icons.ARROW_BACK, tooltip=t("products.back"), on_click=lambda _: ctx.back()),
            ft.Text(p.title, size=20, weight=ft.FontWeight.BOLD, selectable=True, expand=True),
        ],
        vertical_alignment=ft.CrossAxisAlignment.CENTER,
    )
    gallery_col, info_col = ENLARGED_COLUMNS if ctx.zoomed else COLUMNS
    cells: list[ft.Control] = [
        ft.Container(_gallery(page, ctx), col=gallery_col),
        ft.Container(_info(page, ctx), col=info_col),
    ]
    body = ft.ResponsiveRow(
        cells,
        spacing=20,
        run_spacing=16,
        vertical_alignment=ft.CrossAxisAlignment.START,
    )
    return ft.Column([header, body], spacing=12)


def _gallery(page: ft.Page, ctx: ProductPageContext) -> ft.Control:
    pictures = pictures_of(ctx.view, ctx.details)
    frame = {"height": BIG_PICTURE_HEIGHT, "bgcolor": ft.Colors.SURFACE_CONTAINER_HIGHEST, "border_radius": 10}
    if not pictures:
        big = ft.Container(
            ft.Icon(ft.Icons.INVENTORY_2_OUTLINED, size=64, color=tk.MUTED), alignment=ft.Alignment.CENTER, **frame
        )
        return ft.Column([big])
    picked = ctx.picked if ctx.picked in pictures else pictures[0]
    index = pictures.index(picked)
    label = t("picture.product_of", name=ctx.view.product.title)
    if ctx.zoomed:
        big = enlarged_view(
            page,
            ctx.browsers,
            label,
            pictures,
            index,
            ctx.image,
            on_close=lambda: ctx.set_zoom(False),
            on_step=ctx.step,
        )
        return ft.Column(
            [big, *([_thumbnails(ctx, pictures, picked, label)] if len(pictures) > 1 else [])],
            spacing=10,
            horizontal_alignment=ft.CrossAxisAlignment.STRETCH,
        )
    big = tk.plain_button(
        ft.Container(
            content=ft.Image(src=ctx.image(picked), fit=ft.BoxFit.CONTAIN, border_radius=8, semantics_label=label),
            alignment=ft.Alignment.CENTER,
            padding=10,
            **frame,
        ),
        lambda _: ctx.set_zoom(True),
        t("prizes.view_bigger"),
        radius=10,
    )
    if len(pictures) == 1:
        return ft.Column([big])
    top = (BIG_PICTURE_HEIGHT - ARROW_SIZE) / 2
    layers: list[ft.Control] = [
        big,
        picture_arrow(False, lambda: ctx.step(-1), left=8, top=top),
        picture_arrow(True, lambda: ctx.step(1), right=8, top=top),
    ]
    framed = ft.Stack(layers, height=BIG_PICTURE_HEIGHT)
    counter = ft.Text(t("common.picture_of", n=index + 1, total=len(pictures)), size=12, color=tk.MUTED)
    return ft.Column(
        [framed, counter, _thumbnails(ctx, pictures, picked, label)],
        spacing=10,
        horizontal_alignment=ft.CrossAxisAlignment.STRETCH,
    )


def _thumbnails(ctx: ProductPageContext, pictures: tuple[str, ...], picked: str, label: str) -> ft.Row:
    """A thumbnail per picture; the one shown big has a coloured border. Clicking one shows it big."""
    return ft.Row(
        [
            tk.plain_button(
                ft.Container(
                    content=ft.Image(src=ctx.image(url), fit=ft.BoxFit.CONTAIN, border_radius=4, semantics_label=label),
                    width=THUMB,
                    height=THUMB,
                    padding=4,
                    bgcolor=ft.Colors.SURFACE_CONTAINER_HIGHEST,
                    border=ft.Border.all(
                        2 if url == picked else 1, ft.Colors.PRIMARY if url == picked else ft.Colors.OUTLINE_VARIANT
                    ),
                    border_radius=6,
                ),
                lambda _, url=url: ctx.pick(url),
                t("products.show_picture"),
                radius=6,
            )
            for url in pictures
        ],
        spacing=6,
        run_spacing=6,
        wrap=True,
    )


def _info(page: ft.Page, ctx: ProductPageContext) -> ft.Control:
    p, details = ctx.view.product, ctx.details
    parts: list[ft.Control] = [
        ft.Row(product_badges(ctx.view, ctx.now, ctx.today), spacing=6, run_spacing=6, wrap=True),
        ft.Text(release_text(p.release_date, ctx.today), size=14, color=tk.MUTED),
        ft.Text(p.price or t("products.no_price"), size=16, weight=ft.FontWeight.W_600),
    ]
    if details is None and ctx.problem:
        parts.append(
            ft.Text(
                t("products.details_failed", error=shorten(ctx.problem, PROBLEM_LENGTH)),
                color=tk.color("danger"),
                size=13,
            )
        )
    elif details is None:
        parts.append(
            ft.Row(
                [
                    ft.ProgressRing(width=14, height=14, stroke_width=2),
                    ft.Text(t("products.loading"), size=13, color=tk.MUTED),
                ],
                spacing=8,
            )
        )
    else:
        parts += [ft.Text(line, size=14, selectable=True) for line in details.lead]
        parts += [_fact(label, value) for label, value in details.facts]
        if details.notes:
            parts.append(
                ft.Column([ft.Text(n, size=11, color=tk.MUTED, selectable=True) for n in details.notes], spacing=2)
            )
    parts.append(
        ft.Row([
            ft.FilledTonalButton(
                t("products.product_page"),
                icon=ft.Icons.OPEN_IN_NEW,
                tooltip=p.link,
                on_click=lambda _: tk.open_url(page, ctx.browsers, p.link),
            )
        ])
    )
    if ctx.history:
        parts += [tk.section_title(t("card.history")), history_panel(ctx.history)]
    return ft.Column(parts, spacing=10)


def _fact(label: str, value: str) -> ft.Control:
    return ft.Column(
        [tk.section_title(label), ft.Text(value, size=13, selectable=True)],
        spacing=2,
    )
