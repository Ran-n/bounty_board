#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.603426
Revised: 2026/10/04 16:56:04.179485

App frame: navigation rail, header with check status and "Check now", and
the active tab. Refreshes when the scheduler reports new data.
"""

import logging

import flet as ft

from bounty_board.application.services import AppServices
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import relative_time
from bounty_board.ui.views.alerts import AlertsView
from bounty_board.ui.views.events import EventsView
from bounty_board.ui.views.map import MapView
from bounty_board.ui.views.regionals import RegionalsView
from bounty_board.ui.views.settings import SettingsView

logger = logging.getLogger("bounty_board.ui.shell")

ALERTS_TAB = 3
SETTINGS_TAB = 4


class Shell:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._tabs = [
            ("Regionals", ft.Icons.EMOJI_EVENTS_OUTLINED, RegionalsView(page, services)),
            ("All events", ft.Icons.VIEW_MODULE_OUTLINED, EventsView(page, services)),
            ("Map", ft.Icons.MAP_OUTLINED, MapView(page, services)),
            ("Alerts", ft.Icons.NOTIFICATIONS_OUTLINED, AlertsView(page, services, on_read=self.refresh_status)),
            ("Settings", ft.Icons.SETTINGS_OUTLINED, SettingsView(page, services)),
        ]
        self._index = 0
        self._rail = ft.NavigationRail(
            selected_index=0,
            label_type=ft.NavigationRailLabelType.ALL,
            min_width=88,
            on_change=self._navigate,
            destinations=[ft.NavigationRailDestination(icon=icon, label=label) for label, icon, _ in self._tabs],
        )
        self._title = ft.Text(size=22, weight=ft.FontWeight.BOLD)
        self._status = ft.Text(size=12, color=tk.MUTED)
        self._spinner = ft.ProgressRing(width=16, height=16, stroke_width=2, visible=False)
        self._check = ft.FilledButton("Check now", icon=ft.Icons.REFRESH, on_click=lambda _: self.check_now())
        self._content = ft.Container(expand=True)
        header = ft.Row(
            [self._title, ft.Container(expand=True), self._spinner, self._status, self._check],
            vertical_alignment=ft.CrossAxisAlignment.CENTER,
            spacing=10,
        )
        self.control = ft.Row(
            [
                self._rail,
                ft.VerticalDivider(width=1),
                ft.Container(ft.Column([header, self._content], expand=True, spacing=12), expand=True, padding=16),
            ],
            expand=True,
        )

    def start(self) -> None:
        self._show_tab(0)

    def check_now(self) -> None:
        logger.info("check requested from the UI")
        self._s.scheduler.trigger_check()
        self._s.scheduler.checking = True
        self.refresh_status()
        self._page.update()

    def refresh(self) -> None:
        """Re-read data for the visible tab (Settings is left alone so edits in progress survive)."""
        if self._index != SETTINGS_TAB:
            self._tabs[self._index][2].refresh()
        self.refresh_status()

    def rerender(self) -> None:
        """Rebuild the visible tab, Settings included (used after a theme change)."""
        self._show_tab(self._index)

    def refresh_status(self) -> None:
        scheduler, board = self._s.scheduler, self._s.board
        self._spinner.visible = scheduler.checking
        self._check.disabled = scheduler.checking
        self._status.color = tk.MUTED
        if scheduler.checking:
            self._status.value = "Checking the official site…"
        elif scheduler.last_error:
            self._status.value, self._status.color = f"Background error: {scheduler.last_error}", tk.color("danger")
        else:
            self._status.value, self._status.color = self._last_run_text()
        unread = board.unread_count()
        self._rail.destinations[ALERTS_TAB].icon = ft.Icon(
            ft.Icons.NOTIFICATIONS_OUTLINED, badge=ft.Badge(label=str(unread)) if unread else None
        )

    def _last_run_text(self) -> tuple[str, str]:
        run = self._s.board.last_run()
        if run is None or run.outcome is None:
            return "Not checked yet", tk.MUTED
        ago = relative_time(run.started_at, self._s.board.now())
        if not run.outcome.ok:
            return f"Last check failed {ago}: {run.outcome.error[:120]}", tk.color("danger")
        text = f"Checked {ago} · {run.outcome.pages_found} events · {run.outcome.regionals_found} Regionals"
        if run.outcome.error:
            return text + " · some pages failed", tk.color("changed")
        return text, tk.MUTED

    def _navigate(self, e) -> None:
        self._show_tab(int(e.control.selected_index))
        self._page.update()

    def _show_tab(self, index: int) -> None:
        self._index = index
        label, _, view = self._tabs[index]
        self._title.value = label
        view.refresh()
        self._content.content = view.control
        self.refresh_status()
