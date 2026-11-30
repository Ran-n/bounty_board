#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 12:38:11.355715
Revised: 2026/11/21 19:17:22.699163

Store events on the Map tab: one pin per store (its upcoming events
together), its label and tooltip text, and the side panel listing them. Store
pins carry a shop icon and the "info" colour so they read apart from
tournament pins. Each event
in the panel has a chip per player signed in to TCG+ to register or cancel
them (``store_entry``), and a Details button that unfolds everything the
TCG+ app shows for the event (``store_details``).
"""

import datetime as dt
from collections.abc import Callable
from itertools import groupby

import flet as ft

from bounty_board.application.board import StoreEventView
from bounty_board.i18n import format_date, t, tn
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import countdown, distance_label
from bounty_board.ui.views.store_bits import favourite_store_button, store_badges
from bounty_board.ui.views.store_details import EventDetails
from bounty_board.ui.views.store_entry import EntryActions

type StorePlace = tuple[StoreEventView, ...]
"""One store's upcoming events, soonest first (all at the store's coordinates)."""

STORE_NAME_CHARS = 20
"""Longest store name on a pin's label; longer ones are cut with an ellipsis."""


def store_places(views: list[StoreEventView], now: dt.datetime, focus_store: int | None) -> list[StorePlace]:
    """Upcoming, still-listed, located store events grouped by store; every one of the focused store."""

    def shown(v: StoreEventView) -> bool:
        listed = v.removed_at is None and not v.event.cancelled and not v.is_past(now)
        return v.event.coordinates is not None and (listed or v.event.store_id == focus_store)

    ordered = sorted((v for v in views if shown(v)), key=lambda v: (v.event.store_id, v.event.starts_at))
    return [tuple(group) for _, group in groupby(ordered, key=lambda v: v.event.store_id)]


def store_label(place: StorePlace) -> str:
    """A store pin's label: the (shortened) store name and the next event's day."""
    first = place[0].event
    name = first.store_name
    if len(name) > STORE_NAME_CHARS:
        name = name[: STORE_NAME_CHARS - 1].rstrip() + "…"
    return f"{name} · {format_date(first.starts_at, 'day_month').upper()}"


def store_summary(place: StorePlace) -> str:
    """A store pin's tooltip line: the store, its next event's day and time, and how many events it has."""
    first = place[0].event
    line = f"{first.store_name} · {format_date(first.starts_at, 'day_month_time').upper()}"
    return line if len(place) == 1 else f"{line} · {tn('count.events', len(place))}"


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
    badges += store_badges(e, details.count(e.id), details.problem(e.id))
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
    return block + details.panel(v, entry.habits(v))
