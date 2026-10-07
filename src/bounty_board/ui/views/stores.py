#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.177664
Revised: 2026/10/06 12:38:11.560907

Stores tab: store events near home from Bandai TCG+, grouped by day. Each
card has the store (★ marks a favourite: its events always alert), the
event series, time, address, distance, entry fee, places and registration
opening. Search, "Favourites only" and "Show past" are remembered between runs.
"Map" opens the app's Map tab on the store (Google Maps only when it has no
coordinates).
"""

import datetime as dt
from collections.abc import Callable
from itertools import groupby

import flet as ft

from bounty_board.application.board import StoreEventView
from bounty_board.application.services import AppServices
from bounty_board.domain.events import FieldChange
from bounty_board.domain.preferences import Settings
from bounty_board.domain.store_events import fee_text
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import countdown, distance_label, local_stamp, maps_link
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.event_bits import date_block, event_card, history_panel


class StoresView:
    def __init__(
        self, page: ft.Page, services: AppServices, show_on_map: Callable[[StoreEventView], None] | None = None
    ) -> None:
        self._page = page
        self._s = services
        self._show_on_map = show_on_map or (lambda v: self._open(maps_link(v.event.address)))
        self._cards = CardCache()
        saved = services.settings.current.view.stores
        self._views: list[StoreEventView] = []
        self._expanded: set[int] = set()
        self._search = ft.TextField(
            value=saved.query,
            hint_text="Search store, town, series…",
            prefix_icon=ft.Icons.SEARCH,
            dense=True,
            expand=True,
            on_change=lambda _: self._render_and_update(),
            on_blur=lambda _: self._save(),
            on_submit=lambda _: self._save(),
        )
        self._favourites = ft.Switch(
            label="Favourites only", value=saved.favourites_only, on_change=lambda _: self._changed()
        )
        self._past = ft.Switch(label="Show past", value=saved.show_past, on_change=lambda _: self._changed())
        self._count = ft.Text(size=12, color=tk.MUTED)
        self._list = ft.ListView(expand=True, spacing=10, padding=ft.Padding.only(right=12, bottom=20))
        self.control = ft.Column(
            [
                ft.Row([self._search], spacing=8),
                ft.Row([self._favourites, self._past, ft.Container(expand=True), self._count]),
                self._list,
            ],
            expand=True,
            spacing=10,
        )

    def refresh(self) -> None:
        self._views = self._s.board.store_events()
        self._render()

    def save_into(self, s: Settings) -> None:
        f = s.view.stores
        f.query = self._search.value or ""
        f.favourites_only = bool(self._favourites.value)
        f.show_past = bool(self._past.value)

    def visible(self) -> list[StoreEventView]:
        now = self._s.board.now()
        needle = (self._search.value or "").strip().casefold()

        def shown(v: StoreEventView) -> bool:
            e = v.event
            return (
                (bool(self._past.value) or not v.is_past(now))
                and (not self._favourites.value or v.favourite)
                and (not needle or needle in f"{e.store_name} {e.address} {e.series}".casefold())
            )

        return [v for v in self._views if shown(v)]

    def _render(self) -> None:
        shown = self.visible()
        self._count.value = f"{len(shown)} of {len(self._views)} store events"
        self._list.controls = self._items(shown) or [tk.empty_state(self._empty_text(), ft.Icons.STOREFRONT_OUTLINED)]

    def _items(self, shown: list[StoreEventView]) -> list[ft.Control]:
        now, today = self._s.board.now(), self._s.board.today()
        theme, remind = themes.active(), self._s.settings.current.stores.remind_days_before
        items: list[ft.Control] = []
        for day, views in groupby(shown, key=lambda v: v.event.starts_at.date()):
            title = _day_title(day, today)
            items.append(
                self._cards.get(
                    ("day", title, theme),
                    lambda title=title: ft.Container(tk.section_title(title), padding=ft.Padding.only(top=8)),
                )
            )
            for v in views:
                history = self._s.board.store_event_changes(v.event.id) if v.event.id in self._expanded else None
                opens = v.event.registration_opens_at
                key = (
                    v,
                    today,
                    theme,
                    remind,
                    v.is_new(now),
                    v.is_changed(now),
                    v.is_past(now),
                    opens is not None and opens <= now,
                    tuple(history) if history is not None else None,
                )
                items.append(self._cards.get(key, lambda v=v, h=history: self._card(v, now, today, h)))
        self._cards.done()
        return items

    def _empty_text(self) -> str:
        stores = self._s.settings.current
        if not stores.stores.enabled:
            return "Store events are turned off (Settings → Store events)."
        if not stores.home.is_set:
            return "Set your home location in Settings to see store events near you."
        if not self._views:
            return f"No store events within {stores.stores.radius_km} km yet. They are looked up with every check."
        return "No store events match these filters."

    def _card(
        self,
        v: StoreEventView,
        now: dt.datetime,
        today: dt.date,
        history: list[tuple[dt.datetime, FieldChange]] | None,
    ) -> ft.Container:
        e = v.event
        removed = v.removed_at is not None
        crossed = ft.TextStyle(decoration=ft.TextDecoration.LINE_THROUGH) if removed or e.cancelled else None
        star = ft.IconButton(
            ft.Icons.STAR if v.favourite else ft.Icons.STAR_BORDER,
            icon_color=tk.color("accent") if v.favourite else tk.MUTED,
            tooltip="Favourite store: its events always alert" if v.favourite else "Mark as favourite store",
            on_click=lambda _, store=e.store_id: self._toggle_favourite(store),
        )
        title = ft.Row(
            [ft.Text(e.store_name, size=16, weight=ft.FontWeight.W_600, style=crossed, expand=True), star],
            spacing=4,
            vertical_alignment=ft.CrossAxisAlignment.CENTER,
        )
        body = ft.Column(
            [
                title,
                ft.Text(f"{e.starts_at:%A %H:%M} · {e.series}", size=13, color=tk.MUTED),
                ft.Text(e.address, size=13, color=tk.MUTED, selectable=True),
                ft.Row(
                    _badges(v, now, today, self._s.settings.current.stores.remind_days_before), spacing=6, wrap=True
                ),
                self._actions(v, history is not None),
                *([history_panel(history)] if history is not None else []),
            ],
            spacing=3,
            expand=True,
        )
        faded = removed or e.cancelled or v.is_past(now)
        return event_card(date_block(str(e.starts_at.day), f"{e.starts_at:%b}".upper()), body, faded)

    def _actions(self, v: StoreEventView, history_open: bool) -> ft.Row:
        e = v.event
        buttons: list[ft.Control] = [
            ft.FilledTonalButton(
                "Open in TCG+",
                icon=ft.Icons.OPEN_IN_NEW,
                disabled=v.removed_at is not None,
                tooltip="Event page on Bandai TCG+, where you register",
                on_click=lambda _: self._open(e.link),
            ),
            ft.TextButton("Map", icon=ft.Icons.MAP_OUTLINED, on_click=lambda _: self._show_on_map(v)),
        ]
        if e.store_link:
            buttons.append(ft.TextButton("Store", icon=ft.Icons.LINK, on_click=lambda _: self._open(e.store_link)))
        if v.last_changed_at is not None:
            buttons.append(
                ft.TextButton(
                    "Hide history" if history_open else "History",
                    icon=ft.Icons.HISTORY,
                    on_click=lambda _: self._toggle_history(e.id),
                )
            )
        return ft.Row(buttons, spacing=2, wrap=True)

    def _open(self, url: str) -> None:
        tk.open_url(self._page, url)

    def _toggle_favourite(self, store_id: int) -> None:
        self._s.stores.toggle_favourite(store_id)
        self._views = self._s.board.store_events()
        self._render_and_update()

    def _toggle_history(self, event_id: int) -> None:
        self._expanded ^= {event_id}
        self._render_and_update()

    def _save(self) -> None:
        self._s.settings.update(self.save_into)

    def _changed(self) -> None:
        self._save()
        self._render_and_update()

    def _render_and_update(self) -> None:
        self._render()
        self._page.update()


def _day_title(day: dt.date, today: dt.date) -> str:
    named = {0: "Today", 1: "Tomorrow"}.get((day - today).days)
    return f"{named} · {day:%a %d %b}" if named else f"{day:%A %d %B}"


def _badges(v: StoreEventView, now: dt.datetime, today: dt.date, remind_days: int) -> list[ft.Control]:
    e = v.event
    out: list[ft.Control] = []
    if v.removed_at is not None:
        out.append(tk.badge("REMOVED", "removed", f"Gone from TCG+ since {local_stamp(v.removed_at)}"))
    if e.cancelled:
        out.append(tk.badge("CANCELLED", "removed"))
    if v.is_new(now):
        out.append(tk.badge("NEW", "new", f"First seen {local_stamp(v.first_seen)}"))
    if v.is_changed(now):
        out.append(tk.badge("CHANGED", "changed", f"Changed {local_stamp(v.last_changed_at)}"))
    days = v.days_until(today)
    label = None if v.is_past(now) else countdown(days)
    if label:
        out.append(tk.badge(label, "soon" if days <= remind_days else None))
    opens = e.registration_opens_at
    if opens is not None and not v.is_past(now):
        verb = "Registration opened" if opens <= now else "Registration opens"
        out.append(tk.badge(f"{verb} {opens.astimezone():%d %b %H:%M}", "info"))
    fee = fee_text(e.entry_fee)
    if fee:
        out.append(tk.badge(fee if fee == "Free" else f"{fee} entry", tooltip="Entry fee"))
    if e.capacity is not None:
        out.append(tk.badge(f"{e.capacity} places", tooltip="Maximum players"))
    if e.lottery:
        out.append(tk.badge("LOTTERY", "info", "Places are drawn by lottery among those who apply"))
    distance = distance_label(v.distance_km)
    if distance:
        out.append(tk.badge(distance, tooltip="Distance from home"))
    return out
