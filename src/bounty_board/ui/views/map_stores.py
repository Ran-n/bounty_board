#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 12:38:11.355715
Revised: 2026/10/06 12:38:11.355715

Store events on the Map tab: one pin per store (its upcoming events
together), and the side panel listing them. Store pins carry a shop icon
and the "info" colour so they read apart from tournament pins.
"""

import datetime as dt
from collections.abc import Callable
from itertools import groupby

import flet as ft
import flet_map as fm

from bounty_board.application.board import StoreEventView
from bounty_board.domain.store_events import fee_text
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import countdown, distance_label

type StorePlace = tuple[StoreEventView, ...]
"""One store's upcoming events, soonest first (all at the store's coordinates)."""

STORE_DOT = 22
STORE_PIN_WIDTH, STORE_PIN_HEIGHT = 190, 60


def store_places(views: list[StoreEventView], now: dt.datetime, focus_store: int | None) -> list[StorePlace]:
    """Upcoming, still-listed, located store events grouped by store; every one of the focused store."""

    def shown(v: StoreEventView) -> bool:
        listed = v.removed_at is None and not v.event.cancelled and not v.is_past(now)
        return v.event.coordinates is not None and (listed or v.event.store_id == focus_store)

    ordered = sorted((v for v in views if shown(v)), key=lambda v: (v.event.store_id, v.event.starts_at))
    return [tuple(group) for _, group in groupby(ordered, key=lambda v: v.event.store_id)]


def store_pin(place: StorePlace, selected: bool, labelled: bool, on_tap: Callable[[int], None]) -> fm.Marker:
    palette, first = themes.active(), place[0]
    fill = palette.fg if selected else palette.role("info")
    if labelled:
        content, width, height = _label(place, fill), STORE_PIN_WIDTH, STORE_PIN_HEIGHT
        alignment = ft.Alignment.TOP_CENTER
    else:
        content, width, height, alignment = _dot(fill), STORE_DOT, STORE_DOT, ft.Alignment.CENTER
    content.tooltip = "\n".join(f"{v.event.store_name} · {v.event.starts_at:%a %d %b %H:%M}" for v in place)
    where = first.event.coordinates
    return fm.Marker(
        content=ft.GestureDetector(
            content=content, on_tap=lambda _: on_tap(first.event.store_id), mouse_cursor=ft.MouseCursor.CLICK
        ),
        coordinates=fm.MapLatitudeLongitude(where.latitude, where.longitude),
        width=width,
        height=height,
        alignment=alignment,
    )


def _dot(fill: str) -> ft.Container:
    palette = themes.active()
    return ft.Container(
        content=ft.Icon(ft.Icons.STOREFRONT, size=13, color=palette.bg),
        bgcolor=fill,
        border=ft.Border.all(2, palette.bg),
        border_radius=6,
        alignment=ft.Alignment.CENTER,
    )


def _label(place: StorePlace, fill: str) -> ft.Column:
    palette, first = themes.active(), place[0].event
    when = f"{first.starts_at:%d %b %H:%M}".upper()
    bottom = when if len(place) == 1 else f"next {when} · {len(place)} events"
    pill = ft.Container(
        content=ft.Row(
            [
                ft.Icon(ft.Icons.STOREFRONT, size=14, color=palette.bg),
                ft.Column(
                    [
                        ft.Text(first.store_name, size=11, weight=ft.FontWeight.BOLD, color=palette.bg, no_wrap=True),
                        ft.Text(bottom, size=10, color=palette.bg, no_wrap=True),
                    ],
                    spacing=0,
                    tight=True,
                ),
            ],
            spacing=5,
            tight=True,
        ),
        bgcolor=fill,
        border=ft.Border.all(1.5, palette.bg),
        border_radius=8,
        padding=ft.Padding.symmetric(horizontal=8, vertical=3),
    )
    return ft.Column(
        [pill, ft.Icon(ft.Icons.ARROW_DROP_DOWN, color=fill, size=22, offset=ft.Offset(0, -0.45))],
        spacing=0,
        tight=True,
        horizontal_alignment=ft.CrossAxisAlignment.CENTER,
    )


def store_panel(
    place: StorePlace,
    today: dt.date,
    open_url: Callable[[str], None],
    toggle_favourite: Callable[[int], None],
    close: Callable[[], None],
) -> list[ft.Control]:
    """Side panel body: the store, with a star, then each of its upcoming events."""
    first = place[0]
    store = first.event
    star = ft.IconButton(
        ft.Icons.STAR if first.favourite else ft.Icons.STAR_BORDER,
        icon_color=tk.color("accent") if first.favourite else tk.MUTED,
        tooltip="Favourite store: its events always alert" if first.favourite else "Mark as favourite store",
        on_click=lambda _: toggle_favourite(store.store_id),
    )
    header = ft.Row([
        ft.Text(store.store_name, size=17, weight=ft.FontWeight.W_600, expand=True),
        star,
        ft.IconButton(ft.Icons.CLOSE, tooltip="Close", on_click=lambda _: close()),
    ])
    body: list[ft.Control] = [header, ft.Text(store.address, size=12, color=tk.MUTED, selectable=True)]
    distance = distance_label(first.distance_km)
    if distance or store.store_link:
        links: list[ft.Control] = [tk.badge(distance, tooltip="Distance from home")] if distance else []
        if store.store_link:
            links.append(ft.TextButton("Store", icon=ft.Icons.LINK, on_click=lambda _: open_url(store.store_link)))
        body.append(ft.Row(links, spacing=6, wrap=True))
    for v in place:
        body += [ft.Divider(height=1), *_event_block(v, today, open_url)]
    return body


def _event_block(v: StoreEventView, today: dt.date, open_url: Callable[[str], None]) -> list[ft.Control]:
    e = v.event
    badges = [tk.badge(x) for x in (countdown(v.days_until(today)),) if x]
    fee = fee_text(e.entry_fee)
    if fee:
        badges.append(tk.badge(fee if fee == "Free" else f"{fee} entry", tooltip="Entry fee"))
    if e.capacity is not None:
        badges.append(tk.badge(f"{e.capacity} places", tooltip="Maximum players"))
    if e.lottery:
        badges.append(tk.badge("LOTTERY", "info", "Places are drawn by lottery among those who apply"))
    if e.cancelled:
        badges.append(tk.badge("CANCELLED", "removed"))
    block: list[ft.Control] = [
        ft.Text(f"{e.starts_at:%a %d %b · %H:%M}", size=14, weight=ft.FontWeight.W_600),
        ft.Text(e.series, size=13, color=tk.MUTED),
    ]
    if badges:
        block.append(ft.Row(badges, spacing=6, wrap=True))
    block.append(
        ft.FilledButton(
            "Open in TCG+",
            icon=ft.Icons.OPEN_IN_NEW,
            tooltip="Event page on Bandai TCG+, where you register",
            on_click=lambda _: open_url(e.link),
        )
    )
    return block
