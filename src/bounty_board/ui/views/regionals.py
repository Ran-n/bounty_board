#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.220277
Revised: 2026/11/15 02:47:40.833933

Tournaments tab (Regionals, Treasure Cups, Extra Grand Battles): filter bar
(search, distance, who's going, tournament types, regions, past/removed) and
the month-grouped list of cards. Filters are remembered between runs.
"""

import datetime as dt
from collections.abc import Callable
from dataclasses import dataclass

import flet as ft

from bounty_board.application.board import RegionalView
from bounty_board.application.board_filters import RegionalFilter, filter_regionals, group_by_month
from bounty_board.application.services import AppServices
from bounty_board.domain.events import FieldChange
from bounty_board.domain.players import Player
from bounty_board.domain.preferences import ALL_REGIONS, Settings
from bounty_board.i18n import label, t, tn
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.calendar_export import export_calendar
from bounty_board.ui.formatting import remembered
from bounty_board.ui.loader import ViewLoader
from bounty_board.ui.picture_stage import EnlargedPicture, Enlarging
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.chip_filter import ALL, ChipFilter
from bounty_board.ui.views.list_controls import search_field
from bounty_board.ui.views.player_filter import PlayerFilter
from bounty_board.ui.views.regional_card import CardContext, regional_card
from bounty_board.ui.views.tournament_panels import TournamentPanels

DISTANCES = (0, 100, 250, 500, 1000, 2000)


@dataclass(frozen=True)
class _Tournaments:
    """What the tab shows, read from the database: the tournaments, the saved players, and the history of each card
    that was open when the read started."""

    views: list[RegionalView]
    players: list[Player]
    history: dict[int, list[tuple[dt.datetime, FieldChange]]]


class RegionalsView:
    def __init__(
        self, page: ft.Page, services: AppServices, show_on_map: Callable[[RegionalView], None] | None = None
    ) -> None:
        self._page = page
        self._s = services
        self._show_on_map = show_on_map or tk.map_not_wired
        saved = services.settings.current.view.regionals
        self._views: list[RegionalView] = []
        self._regions: list[str] = []
        self._history: dict[int, list[tuple[dt.datetime, FieldChange]]] = {}
        self._selected: set[str] | None = set(saved.regions) if saved.regions is not None else None
        self._expanded = set(saved.expanded)
        self._cards: CardCache[ft.Control] = CardCache()
        self._loader = ViewLoader(page, "the tournaments", self._read, self._show)
        self._panels = TournamentPanels(
            page, services, set(saved.prizes_open), set(saved.players_open), self._changed, self.refresh
        )
        self._zoom = EnlargedPicture(self._render_and_update)
        self._pictures = Enlarging(page, services.browsers, services.pictures.image, self._zoom)
        self._types = ChipFilter(saved.types, self._changed)
        self._search = search_field(
            t("tournaments.search"), saved.query, lambda _: self._render_and_update(), self._save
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
        self._going_filter = PlayerFilter(
            self._going,
            t("going.filter.all"),
            t("going.filter.anyone"),
            t("going.filter.tip"),
            t("going.filter.needs_players"),
        )
        self._chips = ft.Row(spacing=6, wrap=True)
        self._count = ft.Text(size=12, color=tk.MUTED)
        self._list = ft.ListView(
            expand=True, spacing=10, padding=ft.Padding.only(right=12, bottom=20), controls=[tk.loading_state()]
        )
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
        """Read the tournaments again on a worker; the list keeps what it shows until they arrive."""
        self._loader.request(frozenset(self._expanded))

    def _read(self, expanded: frozenset[int]) -> _Tournaments:
        board = self._s.board
        views = board.regionals()
        history = {v.id: board.changes(v.id) for v in views if v.id in expanded}
        return _Tournaments(views, self._s.players.all(), history)

    def _show(self, data: _Tournaments) -> None:
        self._views, self._players, self._history = data.views, data.players, data.history
        self._regions = self._s.board.regions(self._views)
        if self._selected is None:
            followed = self._s.settings.current.regions
            self._selected = set(self._regions) if ALL_REGIONS in followed else set(followed) & set(self._regions)
        self._render()
        self._page.update()

    def save_into(self, s: Settings) -> None:
        """Copy the current filters into ``s`` (they are restored on the next start)."""
        f = s.view.regionals
        f.query = self._search.value or ""
        f.regions = sorted(self._selected) if self._selected is not None else None
        f.show_past = bool(self._past.value)
        f.show_removed = bool(self._removed.value)
        f.max_distance_km = int(self._distance.value or 0)  # kept while it is greyed out for want of a home
        f.types = self._types.saved
        f.going = self._going.value or ""
        existing = [v.id for v in self._views] if self._loader.loaded else None
        f.expanded = remembered(self._expanded, existing)
        f.prizes_open = remembered(self._panels.prizes, existing)
        f.players_open = remembered(self._panels.players, existing)

    def _save(self) -> None:
        tk.save_settings(self._page, self._s.settings, self.save_into)

    def _max_distance_km(self) -> int:
        """The distance filter in force: none while there is no home to measure from, whatever is picked."""
        if not self._s.settings.current.home.is_set:
            return 0
        return int(self._distance.value or 0)

    def _filtered(self) -> list[RegionalView]:
        f = RegionalFilter(
            regions=frozenset(self._selected or ()),
            query=self._search.value or "",
            types=self._types.selected,
            show_past=bool(self._past.value),
            show_removed=bool(self._removed.value),
            max_distance_km=self._max_distance_km(),
            going=self._going_filter.picked(),
        )
        return filter_regionals(self._views, f, self._s.board.today()) if self._selected else []

    def _render(self) -> None:
        if not self._loader.loaded:  # the loading state stays until the first read is shown
            return
        home_set = self._s.settings.current.home.is_set
        self._distance.disabled = not home_set
        self._distance.tooltip = None if home_set else t("tournaments.distance_needs_home")
        self._going_filter.set_players(self._players)  # a filter on a deleted player falls back to everything
        self._types.set_options(self._s.board.tournament_types(self._views))
        chips: list[ft.Control] = [
            self._chip(ALL, set(self._regions) == self._selected),
            *(self._chip(r, r in (self._selected or ())) for r in self._regions),
        ]
        self._chips.controls = chips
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
                history = self._history.get(v.id) if v.id in self._expanded else None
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
                    object() if self._panels.prizes_open(v.id) else None,
                    self._panels.players_open(v.id),
                    tuple(players),
                    self._panels.going(v),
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
            pictures=self._pictures,
            panels=self._panels,
            players=players,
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
        self._changed()
        self.refresh()  # the card's history is read for it, once it is shown open

    def _export(self, views: list[RegionalView]) -> None:
        name = "tournament.ics" if len(views) == 1 else "tournaments.ics"
        export_calendar(self._page, self._s.board, views, name)

    def _changed(self) -> None:
        self._save()
        self._render_and_update()

    def _render_and_update(self) -> None:
        self._render()
        self._page.update()
