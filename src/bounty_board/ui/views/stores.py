#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.177664
Revised: 2026/11/21 19:17:22.483523

Stores tab: store events near home from Bandai TCG+, grouped by day. Each
card has the store (★ marks a favourite: its events always alert), the
event series, time, address, distance, entry fee, places and registration
opening, and a chip per player signed in to TCG+ to register or cancel
them (``store_entry``), and a Details button that unfolds everything the
TCG+ app shows for the event (``store_details``). Search, the registered filter (every event, those
anyone signed in to TCG+ is entered in, or one player's), the event type menu
(a checklist with how many events of each type the other filters leave),
"Favourites only", "Show past" and the radius are remembered between runs.
The radius slider filters the list as it moves; letting go of it past the
area already searched searches TCG+ again at once (``radius_filter``). "Map" opens
the app's Map tab on the store (Google Maps only when it has no coordinates).

Clicking a store's name opens its page in place of the list: address,
distance, website, whether its events alert, the button that makes it a
favourite, and all its events. The open store is remembered between runs.
"""

import datetime as dt
from collections import Counter
from collections.abc import Callable
from dataclasses import dataclass
from itertools import groupby

import flet as ft

from bounty_board.application.board import StoreEventView
from bounty_board.application.services import AppServices
from bounty_board.domain.events import FieldChange
from bounty_board.domain.preferences import Settings
from bounty_board.domain.store_event_kinds import store_event_kinds
from bounty_board.i18n import format_date, label, t, tn
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import countdown, distance_label, local_stamp, remembered
from bounty_board.ui.loader import ViewLoader
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.check_menu import CheckMenu
from bounty_board.ui.views.event_bits import date_block, event_card, history_panel
from bounty_board.ui.views.list_controls import search_field
from bounty_board.ui.views.player_filter import PlayerFilter
from bounty_board.ui.views.radius_filter import RadiusFilter
from bounty_board.ui.views.store_bits import favourite_store_button, store_badges, toggle_favourite_store
from bounty_board.ui.views.store_details import EventDetails
from bounty_board.ui.views.store_entry import EntryActions, EntryPlayers, read_entry_players


@dataclass(frozen=True)
class _Stores:
    """What the tab shows, read from the database: the store events near home, the history of each card open when
    the read started, and who is signed in to TCG+."""

    views: list[StoreEventView]
    history: dict[int, list[tuple[dt.datetime, FieldChange]]]
    entry: EntryPlayers


class StoresView:
    def __init__(
        self, page: ft.Page, services: AppServices, show_on_map: Callable[[StoreEventView], None] | None = None
    ) -> None:
        self._page = page
        self._s = services
        self._show_on_map = show_on_map or tk.map_not_wired
        self._cards: CardCache[ft.Control] = CardCache()
        self._entry = EntryActions(page, services, self._render_and_update, self.refresh)
        self._details = EventDetails(page, services, self._render_and_update)
        self._loader = ViewLoader(page, "the store events", self._read, self._show)
        saved = services.settings.current.view.stores
        self._views: list[StoreEventView] = []
        self._history: dict[int, list[tuple[dt.datetime, FieldChange]]] = {}
        self._expanded = set(saved.history_open)
        self._store: int | None = saved.open_store
        """TCG+ ID of the store whose page is shown instead of the list."""
        self._search = search_field(t("stores.search"), saved.query, lambda _: self._render_and_update(), self._save)
        self._favourites = ft.Switch(
            label=t("filter.favourites_only"), value=saved.favourites_only, on_change=lambda _: self._changed()
        )
        self._past = ft.Switch(label=t("filter.show_past"), value=saved.show_past, on_change=lambda _: self._changed())
        self._types = CheckMenu(
            saved.types, self._changed, kind_label, title=t("filter.type"), tooltip=t("badge.event_type")
        )
        self._registered = ft.Dropdown(
            value=saved.registered,
            dense=True,
            width=240,
            leading_icon=ft.Icons.HOW_TO_REG,
            on_select=lambda _: self._changed(),
        )
        self._registered_filter = PlayerFilter(
            self._registered,
            t("entry.filter.all"),
            t("entry.filter.anyone"),
            t("entry.filter.tip"),
            t("entry.filter.needs_players"),
        )
        self._radius = RadiusFilter(page, services.settings, self._radius_moved, self._radius_picked)
        self._searching = ft.Row(
            [ft.ProgressRing(width=14, height=14, stroke_width=2), ft.Text(t("stores.searching"), size=12)],
            spacing=6,
            visible=False,
        )
        self._count = ft.Text(size=12, color=tk.MUTED)
        self._list = ft.ListView(
            expand=True, spacing=10, padding=ft.Padding.only(right=12, bottom=20), controls=[tk.loading_state()]
        )
        self._filters = ft.Column(
            [
                ft.Row([self._search, self._registered, self._types.control], spacing=8),
                ft.Row([
                    self._favourites,
                    self._past,
                    self._radius.control,
                    ft.Container(expand=True),
                    self._searching,
                    self._count,
                ]),
            ],
            spacing=10,
        )
        self.control = ft.Column([self._filters, self._list], expand=True, spacing=10)

    def refresh(self) -> None:
        """Read the events (at the radius now chosen) and who is signed in, on a worker; the list keeps what it
        shows until they arrive."""
        self._radius.sync()
        self._request()

    def _request(self) -> None:
        self._loader.request((self._radius.km, frozenset(self._expanded)))

    def _read(self, args: tuple[int, frozenset[int]]) -> _Stores:
        radius_km, expanded = args
        board = self._s.board
        views = board.store_events(radius_km)
        history = {v.event.id: board.store_event_changes(v.event.id) for v in views if v.event.id in expanded}
        return _Stores(views, history, read_entry_players(self._s))

    def _show(self, data: _Stores) -> None:
        self._views, self._history = data.views, data.history
        self._entry.apply(data.entry)
        self._render()
        self._page.update()

    def save_into(self, s: Settings) -> None:
        f = s.view.stores
        f.query = self._search.value or ""
        f.favourites_only = bool(self._favourites.value)
        f.show_past = bool(self._past.value)
        f.types = self._types.saved
        f.open_store = self._store
        f.registered = self._registered_filter.value
        f.history_open = remembered(self._expanded, [v.event.id for v in self._views] if self._loader.loaded else None)

    def visible(self) -> list[StoreEventView]:
        kinds = self._types.selected
        return [v for v in self._unfiltered_by_type() if v.event.kind in kinds]

    def _unfiltered_by_type(self, registered: bool = True) -> list[StoreEventView]:
        """Events the search, "Favourites only", "Show past" and (unless ``registered`` is off) the registered
        filter leave, of any type."""
        now = self._s.board.now()
        needle = (self._search.value or "").strip().casefold()
        players = self._registered_filter.picked() if registered else None

        def shown(v: StoreEventView) -> bool:
            e = v.event
            return (
                (bool(self._past.value) or not v.is_past(now))
                and (not self._favourites.value or v.favourite)
                and (not needle or needle in f"{e.store_name} {e.address} {e.series} {e.kind}".casefold())
                and (players is None or self._entry.entered_by(e.id, players))
            )

        return [v for v in self._views if shown(v)]

    def store_events(self, store_id: int) -> list[StoreEventView]:
        """Every event of one store, soonest first, whatever the filters."""
        return [v for v in self._views if v.event.store_id == store_id]

    def open_store(self, store_id: int | None) -> None:
        """Show a store's page (``None``: back to the list)."""
        self._store = store_id
        self._changed()

    def _render(self) -> None:
        if not self._loader.loaded:  # the loading state stays until the first read is shown
            return
        scheduler = self._s.scheduler
        self._searching.visible = scheduler.checking_stores or scheduler.checking
        if self._registered_filter.set_players(self._entry.players):
            self._save()  # the player is signed out or gone: back to every event, and remembered so
        kinds = store_event_kinds(v.event for v in self._views)
        left = Counter(v.event.kind for v in self._unfiltered_by_type())
        self._types.set_options(kinds, {k: left[k] for k in kinds})
        own = self.store_events(self._store) if self._store is not None else []
        if not own:
            self._store = None  # no longer listed near home: back to the list
        self._filters.visible = not own
        if own:
            self._details.load_open(v.event.id for v in own)
            self._details.load_counts(own, self._s.board.now())
            self._list.controls = self._store_page(own)
        else:
            shown = self.visible()
            self._details.load_open(v.event.id for v in shown)
            self._details.load_counts(shown, self._s.board.now())
            self._count.value = t("count.of", shown=len(shown), total=tn("count.store_events", len(self._views)))
            self._list.controls = self._items(shown) or [
                tk.empty_state(self._empty_text(), ft.Icons.STOREFRONT_OUTLINED)
            ]
        self._cards.done()

    def _items(self, shown: list[StoreEventView], in_store: bool = False) -> list[ft.Control]:
        now, today = self._s.board.now(), self._s.board.today()
        items: list[ft.Control] = []
        for day, views in groupby(shown, key=lambda v: v.event.starts_at.date()):
            items.append(self._section(_day_title(day, today)))
            items += [self._cached_card(v, now, today, in_store) for v in views]
        return items

    def _section(self, title: str) -> ft.Control:
        return self._cards.get(
            ("day", title, themes.active()),
            lambda: ft.Container(tk.section_title(title), padding=ft.Padding.only(top=8)),
        )

    def _cached_card(self, v: StoreEventView, now: dt.datetime, today: dt.date, in_store: bool) -> ft.Control:
        history = self._history.get(v.event.id) if v.event.id in self._expanded else None
        opens = v.event.registration_opens_at
        key = (
            v,
            in_store,
            today,
            themes.active(),
            self._s.settings.current.stores.remind_days_before,
            v.is_new(now),
            v.is_changed(now),
            v.is_past(now),
            opens is not None and opens <= now,
            tuple(history) if history is not None else None,
            self._entry.key(v),
            self._details.key(v),
            self._details.count_key(v),
        )
        return self._cards.get(key, lambda: self._card(v, now, today, history, in_store))

    def _store_page(self, own: list[StoreEventView]) -> list[ft.Control]:
        """The open store: its details, then its upcoming events by day, then its past ones (latest first)."""
        now, today = self._s.board.now(), self._s.board.today()
        upcoming = [v for v in own if not v.is_past(now)]
        past = [v for v in own if v.is_past(now)]
        items: list[ft.Control] = [self._store_header(own, len(upcoming), len(past))]
        items += self._items(upcoming, in_store=True) or [
            tk.empty_state(t("stores.none_upcoming"), ft.Icons.EVENT_BUSY_OUTLINED)
        ]
        if past:
            items.append(self._section(t("stores.past_events")))
            items += [self._cached_card(v, now, today, in_store=True) for v in reversed(past)]
        return items

    def _store_header(self, own: list[StoreEventView], upcoming: int, past: int) -> ft.Container:
        first = own[0]
        store = first.event
        addresses = list(dict.fromkeys(v.event.address for v in own if v.event.address))
        facts: list[ft.Control] = [tk.badge(tn("stores.upcoming_count", upcoming), "info")]
        if past:
            facts.append(tk.badge(tn("stores.past_count", past)))
        distance = distance_label(first.distance_km)
        if distance:
            facts.append(tk.badge(distance, tooltip=t("badge.distance")))
        facts += [
            tk.badge(kind_label(k), tooltip=t("badge.event_type")) for k in store_event_kinds(v.event for v in own)
        ]
        actions: list[ft.Control] = [
            favourite_store_button(first.favourite, lambda: self._toggle_favourite(store.store_id)),
            ft.TextButton(t("card.map"), icon=ft.Icons.MAP_OUTLINED, on_click=lambda _: self._show_on_map(first)),
        ]
        if store.store_link:
            actions.append(
                ft.TextButton(t("card.website"), icon=ft.Icons.LINK, on_click=lambda _: self._open(store.store_link))
            )
        title = ft.Row(
            [
                ft.IconButton(ft.Icons.ARROW_BACK, tooltip=t("stores.back"), on_click=lambda _: self._back()),
                ft.Icon(ft.Icons.STOREFRONT, color=tk.color("accent") if first.favourite else tk.MUTED),
                ft.Text(store.store_name, size=20, weight=ft.FontWeight.BOLD, selectable=True, expand=True),
            ],
            spacing=8,
            vertical_alignment=ft.CrossAxisAlignment.CENTER,
        )
        return ft.Container(
            ft.Column(
                [
                    title,
                    *(ft.Text(a, size=13, color=tk.MUTED, selectable=True) for a in addresses),
                    ft.Row(facts, spacing=6, wrap=True),
                    ft.Text(self._alert_note(first), size=13, color=tk.MUTED),
                    ft.Row(actions, spacing=6, wrap=True),
                ],
                spacing=6,
            ),
            bgcolor=ft.Colors.SURFACE_CONTAINER_LOW,
            border=ft.Border.all(1, ft.Colors.OUTLINE_VARIANT),
            border_radius=12,
            padding=14,
        )

    def _alert_note(self, v: StoreEventView) -> str:
        stores = self._s.settings.current.stores
        if not stores.kind_alerts(v.event.kind):
            return t("stores.alerts_kind_off", type=kind_label(v.event.kind))
        if v.favourite:
            return t("stores.alerts_favourite")
        if stores.near_enough(v.event.store_id, v.distance_km):
            return t("stores.alerts_near", km=stores.alert_radius_km)
        if stores.alert_radius_km == 0:
            return t("stores.alerts_favourites_only")
        return t("stores.alerts_far", km=stores.alert_radius_km)

    def _empty_text(self) -> str:
        stores = self._s.settings.current
        if not stores.stores.enabled:
            return t("stores.off")
        if not stores.home.is_set:
            return t("stores.needs_home")
        if not self._views:
            return t("stores.empty", km=self._radius.km)
        if self._registered_filter.picked() is not None and self._without_registered_filter():
            return t("entry.filter.empty")
        return t("stores.no_match")

    def _without_registered_filter(self) -> list[StoreEventView]:
        """What the list would show with every other filter but the registered one."""
        kinds = self._types.selected
        return [v for v in self._unfiltered_by_type(registered=False) if v.event.kind in kinds]

    def _card(
        self,
        v: StoreEventView,
        now: dt.datetime,
        today: dt.date,
        history: list[tuple[dt.datetime, FieldChange]] | None,
        in_store: bool = False,
    ) -> ft.Container:
        e = v.event
        removed = v.removed_at is not None
        crossed = ft.TextStyle(decoration=ft.TextDecoration.LINE_THROUGH) if removed or e.cancelled else None
        if in_store:  # the store is the page's header; lead with the event itself
            heading: list[ft.Control] = [
                ft.Text(e.series, size=15, weight=ft.FontWeight.W_600, style=crossed),
                ft.Text(format_date(e.starts_at, "weekday_time"), size=13, color=tk.MUTED),
            ]
        else:
            heading = [
                self._store_link(v, crossed),
                ft.Text(f"{format_date(e.starts_at, 'weekday_time')} · {e.series}", size=13, color=tk.MUTED),
                ft.Text(e.address, size=13, color=tk.MUTED, selectable=True),
            ]
        body = ft.Column(
            [
                *heading,
                ft.Row(
                    _badges(
                        v,
                        now,
                        today,
                        self._s.settings.current.stores.remind_days_before,
                        store_badges(e, self._details.count(e.id), self._details.problem(e.id)),
                    ),
                    spacing=6,
                    wrap=True,
                ),
                *self._entry.row(v, now),
                self._actions(v, history is not None, in_store),
                *self._details.panel(v, self._entry.habits(v)),
                *([history_panel(history)] if history is not None else []),
            ],
            spacing=3,
            expand=True,
        )
        faded = removed or e.cancelled or v.is_past(now)
        return event_card(date_block(str(e.starts_at.day), format_date(e.starts_at, "month").upper()), body, faded)

    def _store_link(self, v: StoreEventView, style: ft.TextStyle | None) -> ft.Control:
        """The store's name, opening its page; a ★ when it is a favourite."""
        e = v.event
        parts: list[ft.Control] = [
            ft.Icon(ft.Icons.STOREFRONT_OUTLINED, size=18, color=tk.MUTED),
            ft.Text(e.store_name, size=16, weight=ft.FontWeight.W_600, style=style),
        ]
        if v.favourite:
            parts.append(ft.Icon(ft.Icons.STAR, size=18, color=tk.color("accent"), tooltip=t("stores.favourite")))
        parts.append(ft.Icon(ft.Icons.CHEVRON_RIGHT, size=18, color=tk.MUTED))
        return tk.plain_button(
            ft.Row(parts, spacing=6, wrap=True, vertical_alignment=ft.CrossAxisAlignment.CENTER),
            lambda _: self.open_store(e.store_id),
            t("stores.details_tip"),
        )

    def _actions(self, v: StoreEventView, history_open: bool, in_store: bool) -> ft.Row:
        e = v.event
        buttons: list[ft.Control] = [
            ft.FilledTonalButton(
                t("card.open_in_tcg_plus"),
                icon=ft.Icons.OPEN_IN_NEW,
                disabled=v.removed_at is not None,
                tooltip=t("card.tcg_plus_tip"),
                on_click=lambda _: self._open(e.link),
            ),
            self._details.button(v),
        ]
        if not in_store:  # the store page has these once, in its header
            buttons.append(
                ft.TextButton(t("card.map"), icon=ft.Icons.MAP_OUTLINED, on_click=lambda _: self._show_on_map(v))
            )
            if e.store_link:
                buttons.append(
                    ft.TextButton(t("card.website"), icon=ft.Icons.LINK, on_click=lambda _: self._open(e.store_link))
                )
        if v.last_changed_at is not None:
            buttons.append(
                ft.TextButton(
                    t("card.hide_history") if history_open else t("card.history"),
                    icon=ft.Icons.HISTORY,
                    on_click=lambda _: self._toggle_history(e.id),
                )
            )
        return ft.Row(buttons, spacing=2, wrap=True)

    def _open(self, url: str) -> None:
        tk.open_url(self._page, self._s.browsers, url)

    def _toggle_favourite(self, store_id: int) -> None:
        if toggle_favourite_store(self._page, self._s, store_id):
            self._request()

    def _back(self) -> None:
        self.open_store(None)

    def _toggle_history(self, event_id: int) -> None:
        self._expanded ^= {event_id}
        self._changed()
        self._request()  # the card's history is read for it, once it is shown open

    def _save(self) -> None:
        tk.save_settings(self._page, self._s.settings, self.save_into)

    def _radius_moved(self) -> None:
        """The list follows the slider as it moves: each step asks for the events at that radius; steps that come
        while one is read are merged into the next (the loader's coalescing)."""
        self._request()

    def _radius_picked(self) -> None:
        """Search TCG+ again when the radius now reaches past the area searched last."""
        settings = self._s.settings.current
        wanted = settings.store_search_radius_km
        if settings.stores.enabled and settings.home.is_set and not self._s.stores.covers(wanted):
            self._s.scheduler.trigger_stores_check()
        self._request()

    def _changed(self) -> None:
        self._save()
        self._render_and_update()

    def _render_and_update(self) -> None:
        self._render()
        self._page.update()


def kind_label(kind: str) -> str:
    """A store event type as shown: the official names stay, "Other" is translated."""
    return label("store_kind", kind)


def _day_title(day: dt.date, today: dt.date) -> str:
    named = {0: "stores.today", 1: "stores.tomorrow"}.get((day - today).days)
    if named:
        return t("stores.day_named", name=t(named), day=format_date(day, "weekday_day_month"))
    return format_date(day, "weekday_long")


def _badges(
    v: StoreEventView, now: dt.datetime, today: dt.date, remind_days: int, event_badges: list[ft.Control]
) -> list[ft.Control]:
    """The card's badges; ``event_badges`` are the fee, players or places and lottery ones (``store_badges``)."""
    e = v.event
    out: list[ft.Control] = []
    if v.removed_at is not None:
        out.append(
            tk.badge(t("badge.removed"), "removed", t("badge.gone_from_tcg_plus", when=local_stamp(v.removed_at)))
        )
    if e.cancelled:
        out.append(tk.badge(t("badge.cancelled"), "removed"))
    if v.is_new(now):
        out.append(tk.badge(t("badge.new"), "new", t("badge.first_seen", when=local_stamp(v.first_seen))))
    if v.last_changed_at is not None and v.is_changed(now):
        out.append(tk.badge(t("badge.changed"), "changed", t("badge.changed_at", when=local_stamp(v.last_changed_at))))
    days = v.days_until(today)
    soon = None if v.is_past(now) else countdown(days)
    if soon:
        out.append(tk.badge(soon, "soon" if days <= remind_days else None))
    opens = e.registration_opens_at
    if opens is not None and not v.is_past(now):
        when = format_date(opens.astimezone(), "day_month_time")
        key = "badge.registration_opened" if opens <= now else "badge.registration_opens"
        out.append(tk.badge(t(key, when=when), "info"))
    out.append(tk.badge(kind_label(e.kind), tooltip=t("badge.event_type")))
    out += event_badges
    distance = distance_label(v.distance_km)
    if distance:
        out.append(tk.badge(distance, tooltip=t("badge.distance")))
    return out
