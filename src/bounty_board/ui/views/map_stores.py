#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 12:38:11.355715
Revised: 2026/10/19 12:45:13.156064

Store events on the Map tab: one pin per store (its upcoming events
together), and the side panel listing them. Store pins carry a shop icon
and the "info" colour so they read apart from tournament pins. Each event
in the panel has a chip per player signed in to TCG+ to register or cancel
them (``store_entry``), and a Details button that unfolds everything the
TCG+ app shows for the event (``store_details``).
"""

import datetime as dt
from collections.abc import Callable
from itertools import groupby

import flet as ft
import flet_map as fm

from bounty_board.application.board import StoreEventView
from bounty_board.i18n import format_date, t, tn
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import countdown, distance_label
from bounty_board.ui.views.map_clusters import text_width
from bounty_board.ui.views.store_bits import favourite_store_button, store_badges
from bounty_board.ui.views.store_details import EventDetails
from bounty_board.ui.views.store_entry import EntryActions

type StorePlace = tuple[StoreEventView, ...]
"""One store's upcoming events, soonest first (all at the store's coordinates)."""

STORE_PIN_WIDTH, STORE_PIN_HEIGHT = 150, 44
STORE_PIN_BODY_HEIGHT = 36
"""How tall a store pin looks (pill and pointer): its footprint when pins are checked for overlap."""
STORE_ICON_WIDTH = 15
"""The shop icon and the gap after it."""


def store_places(views: list[StoreEventView], now: dt.datetime, focus_store: int | None) -> list[StorePlace]:
    """Upcoming, still-listed, located store events grouped by store; every one of the focused store."""

    def shown(v: StoreEventView) -> bool:
        listed = v.removed_at is None and not v.event.cancelled and not v.is_past(now)
        return v.event.coordinates is not None and (listed or v.event.store_id == focus_store)

    ordered = sorted((v for v in views if shown(v)), key=lambda v: (v.event.store_id, v.event.starts_at))
    return [tuple(group) for _, group in groupby(ordered, key=lambda v: v.event.store_id)]


def store_pin(place: StorePlace, selected: bool, on_tap: Callable[[int], None]) -> fm.Marker:
    palette, first = themes.active(), place[0]
    fill = palette.fg if selected else palette.role("info")
    content = _label(place, fill)
    content.tooltip = "\n".join(
        f"{v.event.store_name} · {format_date(v.event.starts_at, 'weekday_day_month_time')}" for v in place
    )
    where = first.event.coordinates
    return fm.Marker(
        content=ft.GestureDetector(
            content=content, on_tap=lambda _: on_tap(first.event.store_id), mouse_cursor=ft.MouseCursor.CLICK
        ),
        coordinates=fm.MapLatitudeLongitude(where.latitude, where.longitude),
        width=STORE_PIN_WIDTH,
        height=STORE_PIN_HEIGHT,
        alignment=ft.Alignment.TOP_CENTER,
    )


def store_pin_width(place: StorePlace) -> float:
    """Width of a store pin's text and icon (without the pill's padding), estimated from its text."""
    return STORE_ICON_WIDTH + max(text_width(place[0].event.store_name, 9.5, bold=True), text_width(_when(place), 8.5))


def _when(place: StorePlace) -> str:
    when = format_date(place[0].event.starts_at, "day_month_time").upper()
    return when if len(place) == 1 else t("stores.next", when=when, events=tn("count.events", len(place)))


def _label(place: StorePlace, fill: str) -> ft.Column:
    palette, first = themes.active(), place[0].event
    bottom = _when(place)
    pill = ft.Container(
        content=ft.Row(
            [
                ft.Icon(ft.Icons.STOREFRONT, size=11, color=palette.on(fill)),
                ft.Column(
                    [
                        ft.Text(
                            first.store_name, size=9.5, weight=ft.FontWeight.BOLD, color=palette.on(fill), no_wrap=True
                        ),
                        ft.Text(bottom, size=8.5, color=palette.on(fill), no_wrap=True),
                    ],
                    spacing=0,
                    tight=True,
                ),
            ],
            spacing=4,
            tight=True,
        ),
        bgcolor=fill,
        border=ft.Border.all(1.5, palette.bg),
        border_radius=7,
        padding=ft.Padding.symmetric(horizontal=5, vertical=1),
    )
    return ft.Column(
        [pill, ft.Icon(ft.Icons.ARROW_DROP_DOWN, color=fill, size=16, offset=ft.Offset(0, -0.45))],
        spacing=0,
        tight=True,
        horizontal_alignment=ft.CrossAxisAlignment.CENTER,
    )


def store_panel(
    place: StorePlace,
    now: dt.datetime,
    today: dt.date,
    entry: EntryActions,
    details: EventDetails,
    open_url: Callable[[str], None],
    toggle_favourite: Callable[[int], None],
    close: Callable[[], None],
) -> list[ft.Control]:
    """Side panel body: the store, its favourite button, then each of its upcoming events."""
    first = place[0]
    store = first.event
    header = ft.Row([
        ft.Text(store.store_name, size=17, weight=ft.FontWeight.W_600, expand=True),
        ft.IconButton(ft.Icons.CLOSE, tooltip=t("common.close"), on_click=lambda _: close()),
    ])
    body: list[ft.Control] = [
        header,
        ft.Text(store.address, size=12, color=tk.MUTED, selectable=True),
        ft.Row([favourite_store_button(first.favourite, lambda: toggle_favourite(store.store_id))]),
    ]
    distance = distance_label(first.distance_km)
    if distance or store.store_link:
        links: list[ft.Control] = [tk.badge(distance, tooltip=t("badge.distance"))] if distance else []
        if store.store_link:
            links.append(
                ft.TextButton(t("card.website"), icon=ft.Icons.LINK, on_click=lambda _: open_url(store.store_link))
            )
        body.append(ft.Row(links, spacing=6, wrap=True))
    for v in place:
        body += [ft.Divider(height=1), *_event_block(v, now, today, entry, details, open_url)]
    return body


def _event_block(
    v: StoreEventView,
    now: dt.datetime,
    today: dt.date,
    entry: EntryActions,
    details: EventDetails,
    open_url: Callable[[str], None],
) -> list[ft.Control]:
    e = v.event
    badges = [tk.badge(x) for x in (countdown(v.days_until(today)),) if x]
    badges += store_badges(e)
    if e.cancelled:
        badges.append(tk.badge(t("badge.cancelled"), "removed"))
    block: list[ft.Control] = [
        ft.Text(format_date(e.starts_at, "weekday_day_month_time"), size=14, weight=ft.FontWeight.W_600),
        ft.Text(e.series, size=13, color=tk.MUTED),
    ]
    if badges:
        block.append(ft.Row(badges, spacing=6, wrap=True))
    block += entry.row(v, now)
    block.append(
        ft.Row(
            [
                ft.FilledTonalButton(
                    t("card.open_in_tcg_plus"),
                    icon=ft.Icons.OPEN_IN_NEW,
                    tooltip=t("card.tcg_plus_tip"),
                    on_click=lambda _: open_url(e.link),
                ),
                details.button(v),
            ],
            spacing=2,
            wrap=True,
        )
    )
    return block + details.panel(v)
