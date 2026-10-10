#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.062215
Revised: 2026/10/10 00:27:07.991379

All events tab: every event page from the official list, as cards. The
search and "Show removed" are remembered between runs.
"""

import datetime as dt

import flet as ft

from bounty_board.application.board import RECENT
from bounty_board.application.services import AppServices
from bounty_board.domain.preferences import Settings
from bounty_board.domain.tracking import TrackedPage
from bounty_board.i18n import t
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import local_stamp
from bounty_board.ui.views.card_cache import CardCache


class EventsView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._pages: list[TrackedPage] = []
        self._cards = CardCache()
        saved = services.settings.current.view.events
        self._search = ft.TextField(
            value=saved.query,
            hint_text=t("events.search"),
            prefix_icon=ft.Icons.SEARCH,
            dense=True,
            expand=True,
            on_change=self._changed,
            on_blur=lambda _: self._save(),
            on_submit=lambda _: self._save(),
        )
        self._removed = ft.Switch(label=t("filter.show_removed"), value=saved.show_removed, on_change=self._toggled)
        self._grid = ft.ResponsiveRow(spacing=10, run_spacing=10)
        self.control = ft.Column(
            [ft.Row([self._search, self._removed]), ft.Column([self._grid], scroll=ft.ScrollMode.AUTO, expand=True)],
            expand=True,
            spacing=10,
        )

    def refresh(self) -> None:
        self._pages = self._s.board.pages()
        self._render()

    def visible(self) -> list[TrackedPage]:
        needle = (self._search.value or "").strip().casefold()
        shown = [
            p
            for p in self._pages
            if (self._removed.value or p.removed_at is None)
            and (not needle or needle in f"{p.page.title} {p.page.kind} {p.page.period}".casefold())
        ]
        return sorted(shown, key=lambda p: (p.removed_at is not None, -p.first_seen.timestamp(), p.page.title))

    def _render(self) -> None:
        shown = self.visible()
        if not shown:
            text = t("events.empty") if not self._pages else t("events.no_match")
            self._grid.controls = [ft.Container(tk.empty_state(text), col=12)]
            return
        now, theme = self._s.board.now(), themes.active()
        self._grid.controls = [
            self._cards.get(
                (p, theme, now - p.first_seen <= RECENT, _recently_changed(p, now)), lambda p=p: self._card(p, now)
            )
            for p in shown
        ]
        self._cards.done()

    def _card(self, tracked: TrackedPage, now) -> ft.Container:
        page = tracked.page
        badges: list[ft.Control] = []
        if tracked.removed_at is not None:
            badges.append(
                tk.badge(t("badge.removed"), "removed", t("badge.gone_since", when=local_stamp(tracked.removed_at)))
            )
        if now - tracked.first_seen <= RECENT:
            badges.append(tk.badge(t("badge.new"), "new", t("badge.first_seen", when=local_stamp(tracked.first_seen))))
        if _recently_changed(tracked, now):
            badges.append(
                tk.badge(
                    t("badge.changed"), "changed", t("badge.changed_at", when=local_stamp(tracked.last_changed_at))
                )
            )
        badges += [tk.badge(kind.strip()) for kind in page.kind.split(",") if kind.strip()]
        return ft.Container(
            content=ft.Column(
                [
                    ft.Row(badges, spacing=6, wrap=True),
                    ft.Text(page.title, weight=ft.FontWeight.W_600, size=15),
                    ft.Text(page.period, size=13, color=tk.MUTED),
                ],
                spacing=4,
            ),
            col={"xs": 12, "md": 6, "xl": 4},
            bgcolor=ft.Colors.SURFACE_CONTAINER_LOW,
            border=ft.Border.all(1, ft.Colors.OUTLINE_VARIANT),
            border_radius=12,
            padding=14,
            opacity=0.5 if tracked.removed_at is not None else 1.0,
            tooltip=page.url,
            on_click=lambda _, url=page.url: tk.open_url(self._page, self._s.browsers, url),
            ink=True,
        )

    def save_into(self, s: Settings) -> None:
        s.view.events.query = self._search.value or ""
        s.view.events.show_removed = bool(self._removed.value)

    def _save(self) -> None:
        self._s.settings.update(self.save_into)

    def _toggled(self, e) -> None:
        self._save()
        self._changed(e)

    def _changed(self, _) -> None:
        self._render()
        self._page.update()


def _recently_changed(tracked: TrackedPage, now: dt.datetime) -> bool:
    return tracked.last_changed_at is not None and now - tracked.last_changed_at <= RECENT
