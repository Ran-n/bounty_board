#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.220277
Revised: 2026/10/10 00:27:08.293667

Tournaments tab (Regionals, Treasure Cups, Extra Grand Battles): filter bar
(search, distance, who's going, tournament types, regions, past/removed) and
the month-grouped list of cards. Filters are remembered between runs.
"""

import datetime as dt
from collections.abc import Callable

import flet as ft

from bounty_board.application.board import RegionalView
from bounty_board.application.board_filters import RegionalFilter, filter_regionals, group_by_month
from bounty_board.application.services import AppServices
from bounty_board.domain.events import FieldChange
from bounty_board.domain.players import Player
from bounty_board.domain.preferences import ALL_REGIONS, GOING_ANYONE, Settings
from bounty_board.i18n import label, t, tn
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.calendar_export import export_calendar
from bounty_board.ui.formatting import maps_link
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.chip_filter import ALL, ChipFilter
from bounty_board.ui.views.event_bits import picture_viewer
from bounty_board.ui.views.regional_card import CardContext, regional_card

DISTANCES = (0, 100, 250, 500, 1000, 2000)


class RegionalsView:
    def __init__(
        self, page: ft.Page, services: AppServices, show_on_map: Callable[[RegionalView], None] | None = None
    ) -> None:
        self._page = page
        self._s = services
        self._show_on_map = show_on_map or (lambda v: tk.open_url(page, services.browsers, maps_link(v.regional.venue)))
        saved = services.settings.current.view.regionals
        self._views: list[RegionalView] = []
        self._regions: list[str] = []
        self._selected: set[str] | None = set(saved.regions) if saved.regions is not None else None
        self._expanded: set[int] = set()
        self._cards = CardCache()
        self._prizes_open: set[int] = set()
        self._players_open: set[int] = set()
        self._types = ChipFilter(saved.types, self._changed)
        self._search = ft.TextField(
            value=saved.query,
            hint_text=t("tournaments.search"),
            prefix_icon=ft.Icons.SEARCH,
            dense=True,
            expand=True,
            on_change=lambda _: self._render_and_update(),
            on_blur=lambda _: self._save(),
            on_submit=lambda _: self._save(),
        )
        self._past = ft.Switch(label=t("filter.show_past"), value=saved.show_past, on_change=lambda _: self._changed())
        self._removed = ft.Switch(
            label=t("filter.show_removed"), value=saved.show_removed, on_change=lambda _: self._changed()
        )
        self._distance = ft.Dropdown(
            value=str(saved.max_distance_km if saved.max_distance_km in DISTANCES else 0),
            dense=True,
            width=170,
            options=[
                ft.DropdownOption(key=str(d), text=t("filter.any_distance") if d == 0 else t("filter.within_km", km=d))
                for d in DISTANCES
            ],
            on_select=lambda _: self._changed(),
        )
        self._players: list[Player] = []
        self._going = ft.Dropdown(
            value=saved.going,
            dense=True,
            width=240,
            leading_icon=ft.Icons.CONFIRMATION_NUMBER_OUTLINED,
            on_select=lambda _: self._changed(),
        )
        self._chips = ft.Row(spacing=6, wrap=True)
        self._count = ft.Text(size=12, color=tk.MUTED)
        self._list = ft.ListView(expand=True, spacing=10, padding=ft.Padding.only(right=12, bottom=20))
        export = ft.TextButton(
            t("tournaments.export"), icon=ft.Icons.CALENDAR_MONTH, on_click=lambda _: self._export(self._filtered())
        )
        self.control = ft.Column(
            [
                ft.Row([self._search, self._distance, self._going, export], spacing=8),
                self._types.control,
                self._chips,
                ft.Row([self._past, self._removed, ft.Container(expand=True), self._count]),
                self._list,
            ],
            expand=True,
            spacing=10,
        )

    def refresh(self) -> None:
        self._views = self._s.board.regionals()
        self._players = self._s.players.all()
        self._regions = self._s.board.regions(self._views)
        if self._selected is None:
            followed = self._s.settings.current.regions
            self._selected = set(self._regions) if ALL_REGIONS in followed else set(followed) & set(self._regions)
        self._render()

    def save_into(self, s: Settings) -> None:
        """Copy the current filters into ``s`` (they are restored on the next start)."""
        f = s.view.regionals
        f.query = self._search.value or ""
        f.regions = sorted(self._selected) if self._selected is not None else None
        f.show_past = bool(self._past.value)
        f.show_removed = bool(self._removed.value)
        f.max_distance_km = int(self._distance.value or 0)
        f.types = self._types.saved
        f.going = self._going.value or ""

    def _save(self) -> None:
        self._s.settings.update(self.save_into)

    def _filtered(self) -> list[RegionalView]:
        f = RegionalFilter(
            regions=frozenset(self._selected or ()),
            query=self._search.value or "",
            types=self._types.selected,
            show_past=bool(self._past.value),
            show_removed=bool(self._removed.value),
            max_distance_km=int(self._distance.value or 0),
            going=self._going_players(),
        )
        return filter_regionals(self._views, f, self._s.board.today()) if self._selected else []

    def _going_players(self) -> frozenset[int] | None:
        """Players the who's going filter keeps tournaments for; ``None`` when it is off."""
        picked = self._going.value or ""
        if picked == GOING_ANYONE:
            return frozenset(p.id for p in self._players if p.id is not None)
        return frozenset({int(picked)}) if picked.isdigit() else None

    def _render_going(self) -> None:
        """Options follow the saved players; a filter on a deleted player falls back to everything."""
        options = [
            ft.DropdownOption(key="", text=t("going.filter.all")),
            ft.DropdownOption(key=GOING_ANYONE, text=t("going.filter.anyone")),
        ] + [ft.DropdownOption(key=str(p.id), text=p.handle) for p in self._players]
        self._going.options = options
        if self._going.value not in {o.key for o in options}:
            self._going.value = ""
        self._going.disabled = not self._players
        self._going.tooltip = t("going.filter.needs_players") if not self._players else t("going.filter.tip")

    def _render(self) -> None:
        home_set = self._s.settings.current.home.is_set
        self._distance.disabled = not home_set
        self._distance.tooltip = None if home_set else t("tournaments.distance_needs_home")
        if not home_set:
            self._distance.value = "0"
        self._render_going()
        self._types.set_options(self._s.board.tournament_types(self._views))
        self._chips.controls = [self._chip(ALL, set(self._regions) == self._selected)] + [
            self._chip(r, r in (self._selected or ())) for r in self._regions
        ]
        shown = self._filtered()
        self._count.value = t("count.of", shown=len(shown), total=tn("count.tournaments", len(self._views)))
        self._list.controls = self._items(shown) or [tk.empty_state(self._empty_text())]

    def _items(self, shown: list[RegionalView]) -> list[ft.Control]:
        board, settings = self._s.board, self._s.settings.current
        now, today = board.now(), board.today()
        players = self._players
        items: list[ft.Control] = []
        theme = themes.active()
        for month, views in group_by_month(shown):
            items.append(
                self._cards.get(
                    ("month", month, theme),
                    lambda month=month: ft.Container(tk.section_title(month), padding=ft.Padding.only(top=8)),
                )
            )
            for v in views:
                history = board.changes(v.id) if v.id in self._expanded else None
                players_open = v.id in self._players_open
                opens = v.registration_opens_at
                key = (
                    v,
                    today,
                    theme,
                    settings.remind_days_before,
                    v.is_new(now),
                    v.is_changed(now),
                    opens is not None and opens <= now,
                    tuple(history) if history is not None else None,
                    # Open prizes are rebuilt each time: their pictures switch to saved copies as they download.
                    object() if v.id in self._prizes_open else None,
                    players_open,
                    tuple(players),
                )
                items.append(self._cards.get(key, lambda v=v, h=history: self._card(v, now, today, h, players)))
        self._cards.done()
        return items

    def _card(
        self,
        v: RegionalView,
        now: dt.datetime,
        today: dt.date,
        history: list[tuple[dt.datetime, FieldChange]] | None,
        players: list[Player],
    ) -> ft.Control:
        ctx = CardContext(
            now=now,
            today=today,
            remind_days=self._s.settings.current.remind_days_before,
            open_url=lambda url: tk.open_url(self._page, self._s.browsers, url),
            add_to_calendar=lambda one: self._export([one]),
            toggle_history=lambda rid: self._toggle(self._expanded, rid),
            history=history,
            show_on_map=self._show_on_map,
            show_picture=picture_viewer(self._page, self._s.browsers, self._s.pictures.image),
            picture_src=self._s.pictures.image,
            toggle_prizes=lambda rid: self._toggle(self._prizes_open, rid),
            prizes_open=v.id in self._prizes_open,
            players=players,
            toggle_going=self._set_going,
            show_players=self._show_players,
            players_open=v.id in self._players_open,
            copy=lambda value, what: tk.copy_to_clipboard(self._page, value, what),
        )
        return regional_card(v, ctx)

    def _empty_text(self) -> str:
        if not self._views:
            return t("tournaments.empty")
        return t("tournaments.no_match")

    def _chip(self, region: str, selected: bool) -> ft.Chip:
        text = t("filter.all") if region == ALL else label("region", region)
        return ft.Chip(label=text, selected=selected, on_select=lambda _: self._toggle_region(region))

    def _toggle_region(self, region: str) -> None:
        everything = set(self._regions)
        if region == ALL:
            self._selected = set() if self._selected == everything else everything
        else:
            self._selected = (self._selected or set()) ^ {region}
        self._changed()

    def _toggle(self, expanded: set[int], regional_id: int) -> None:
        expanded ^= {regional_id}
        self._render_and_update()

    def _show_players(self, regional_id: int, show: bool) -> None:
        if show:
            self._players_open.add(regional_id)
        else:
            self._players_open.discard(regional_id)
        self._render_and_update()

    def _set_going(self, regional_id: int, player_id: int, going: bool) -> None:
        self._s.players.set_going(regional_id, player_id, going)
        self.refresh()
        self._page.update()

    def _export(self, views: list[RegionalView]) -> None:
        name = "tournament.ics" if len(views) == 1 else "tournaments.ics"
        export_calendar(self._page, self._s.board, views, name)

    def _changed(self) -> None:
        self._save()
        self._render_and_update()

    def _render_and_update(self) -> None:
        self._render()
        self._page.update()
