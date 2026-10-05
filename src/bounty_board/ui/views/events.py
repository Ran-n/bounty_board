#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.062215
Revised: 2026/10/04 16:56:03.567709

All events tab: every event page from the official list, as cards.
"""

import flet as ft

from bounty_board.application.board import RECENT
from bounty_board.application.services import AppServices
from bounty_board.domain.tracking import TrackedPage
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import local_stamp


class EventsView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._pages: list[TrackedPage] = []
        self._search = ft.TextField(
            hint_text="Search events…", prefix_icon=ft.Icons.SEARCH, dense=True, expand=True, on_change=self._changed
        )
        self._removed = ft.Switch(label="Show removed", on_change=self._changed)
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
            text = "No events yet." if not self._pages else "No events match."
            self._grid.controls = [ft.Container(tk.empty_state(text), col=12)]
            return
        now = self._s.board.now()
        self._grid.controls = [self._card(p, now) for p in shown]

    def _card(self, tracked: TrackedPage, now) -> ft.Container:
        page = tracked.page
        badges: list[ft.Control] = []
        if tracked.removed_at is not None:
            badges.append(tk.badge("REMOVED", "removed", f"Gone since {local_stamp(tracked.removed_at)}"))
        if now - tracked.first_seen <= RECENT:
            badges.append(tk.badge("NEW", "new", f"First seen {local_stamp(tracked.first_seen)}"))
        if tracked.last_changed_at is not None and now - tracked.last_changed_at <= RECENT:
            badges.append(tk.badge("CHANGED", "changed", f"Changed {local_stamp(tracked.last_changed_at)}"))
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
            on_click=lambda _, url=page.url: tk.open_url(self._page, url),
            ink=True,
        )

    def _changed(self, _) -> None:
        self._render()
        self._page.update()
