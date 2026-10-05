#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.220277
Revised: 2026/10/04 16:56:03.727211

Regionals tab: filter bar (search, regions, past/removed, distance) and the
month-grouped list of event cards.
"""

import flet as ft

from bounty_board.application.board import RegionalView
from bounty_board.application.board_filters import RegionalFilter, filter_regionals, group_by_month
from bounty_board.application.services import AppServices
from bounty_board.domain.preferences import ALL_REGIONS
from bounty_board.ui import toolkit as tk
from bounty_board.ui.calendar_export import export_calendar
from bounty_board.ui.views.regional_card import CardContext, regional_card

DISTANCES = (0, 100, 250, 500, 1000, 2000)


class RegionalsView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._views: list[RegionalView] = []
        self._regions: list[str] = []
        self._selected: set[str] | None = None
        self._expanded: set[int] = set()
        self._search = ft.TextField(
            hint_text="Search city, country, organizer…",
            prefix_icon=ft.Icons.SEARCH,
            dense=True,
            expand=True,
            on_change=lambda _: self._render_and_update(),
        )
        self._past = ft.Switch(label="Show past", on_change=lambda _: self._render_and_update())
        self._removed = ft.Switch(label="Show removed", on_change=lambda _: self._render_and_update())
        self._distance = ft.Dropdown(
            value="0",
            dense=True,
            width=170,
            options=[
                ft.DropdownOption(key=str(d), text="Any distance" if d == 0 else f"Within {d} km") for d in DISTANCES
            ],
            on_select=lambda _: self._render_and_update(),
        )
        self._chips = ft.Row(spacing=6, wrap=True)
        self._count = ft.Text(size=12, color=tk.MUTED)
        self._list = ft.ListView(expand=True, spacing=10, padding=ft.Padding.only(right=12, bottom=20))
        export = ft.TextButton(
            "Export .ics", icon=ft.Icons.CALENDAR_MONTH, on_click=lambda _: self._export(self._filtered())
        )
        self.control = ft.Column(
            [
                ft.Row([self._search, self._distance, export], spacing=8),
                self._chips,
                ft.Row([self._past, self._removed, ft.Container(expand=True), self._count]),
                self._list,
            ],
            expand=True,
            spacing=10,
        )

    def refresh(self) -> None:
        self._views = self._s.board.regionals()
        self._regions = self._s.board.regions(self._views)
        if self._selected is None:
            followed = self._s.settings.current.regions
            self._selected = set(self._regions) if ALL_REGIONS in followed else set(followed) & set(self._regions)
        self._render()

    def _filtered(self) -> list[RegionalView]:
        f = RegionalFilter(
            regions=frozenset(self._selected or ()),
            query=self._search.value or "",
            show_past=bool(self._past.value),
            show_removed=bool(self._removed.value),
            max_distance_km=int(self._distance.value or 0),
        )
        return filter_regionals(self._views, f, self._s.board.today()) if self._selected else []

    def _render(self) -> None:
        home_set = self._s.settings.current.home.is_set
        self._distance.disabled = not home_set
        self._distance.tooltip = None if home_set else "Set your home location in Settings to filter by distance"
        if not home_set:
            self._distance.value = "0"
        self._chips.controls = [self._chip("All", set(self._regions) == self._selected)] + [
            self._chip(r, r in (self._selected or ())) for r in self._regions
        ]
        shown = self._filtered()
        self._count.value = f"{len(shown)} of {len(self._views)} Regionals"
        self._list.controls = self._items(shown) or [tk.empty_state(self._empty_text())]

    def _items(self, shown: list[RegionalView]) -> list[ft.Control]:
        board, settings = self._s.board, self._s.settings.current
        now, today = board.now(), board.today()
        items: list[ft.Control] = []
        for month, views in group_by_month(shown):
            items.append(ft.Container(tk.section_title(month), padding=ft.Padding.only(top=8)))
            for v in views:
                ctx = CardContext(
                    now=now,
                    today=today,
                    remind_days=settings.remind_days_before,
                    open_url=lambda url: tk.open_url(self._page, url),
                    add_to_calendar=lambda one: self._export([one]),
                    toggle_history=self._toggle_history,
                    history=board.changes(v.id) if v.id in self._expanded else None,
                )
                items.append(regional_card(v, ctx))
        return items

    def _empty_text(self) -> str:
        if not self._views:
            return "No Regionals yet. The first check runs right after start-up."
        return "No Regionals match these filters."

    def _chip(self, label: str, selected: bool) -> ft.Chip:
        return ft.Chip(label=label, selected=selected, on_select=lambda _: self._toggle_region(label))

    def _toggle_region(self, region: str) -> None:
        everything = set(self._regions)
        if region == "All":
            self._selected = set() if self._selected == everything else everything
        else:
            self._selected = (self._selected or set()) ^ {region}
        self._render_and_update()

    def _toggle_history(self, regional_id: int) -> None:
        self._expanded ^= {regional_id}
        self._render_and_update()

    def _export(self, views: list[RegionalView]) -> None:
        name = "optcg-regional.ics" if len(views) == 1 else "optcg-regionals.ics"
        export_calendar(self._page, self._s.board, views, name)

    def _render_and_update(self) -> None:
        self._render()
        self._page.update()
