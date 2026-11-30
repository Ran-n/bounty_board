#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.988686
Revised: 2026/11/21 18:34:23.787432

Alerts tab: the notification log, with per-channel delivery results. Each
entry expands in place to show the full text.
"""

from dataclasses import dataclass

import flet as ft

from bounty_board.application.dispatch import DispatchResult
from bounty_board.application.ports.store import NotificationRecord
from bounty_board.application.services import AppServices
from bounty_board.domain.alerts import AlertKind
from bounty_board.domain.preferences import Settings
from bounty_board.i18n import t, tn
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui, unexpected_text
from bounty_board.ui.formatting import channel_label, local_stamp, player_names, relative_time, remembered
from bounty_board.ui.loader import ViewLoader
from bounty_board.ui.views.test_result import show_test_result

ICONS = {
    AlertKind.NEW_EVENT: (ft.Icons.FIBER_NEW_OUTLINED, "new"),
    AlertKind.NEW_REGIONAL: (ft.Icons.FIBER_NEW_OUTLINED, "new"),
    AlertKind.EVENT_CHANGED: (ft.Icons.EDIT_CALENDAR_OUTLINED, "changed"),
    AlertKind.REGIONAL_CHANGED: (ft.Icons.EDIT_CALENDAR_OUTLINED, "changed"),
    AlertKind.EVENT_REMOVED: (ft.Icons.EVENT_BUSY_OUTLINED, "removed"),
    AlertKind.REGIONAL_REMOVED: (ft.Icons.EVENT_BUSY_OUTLINED, "removed"),
    AlertKind.REMINDER: (ft.Icons.ALARM, "soon"),
    AlertKind.REGISTRATION_OPENING: (ft.Icons.HOW_TO_REG_OUTLINED, "info"),
    AlertKind.SITE_WARNING: (ft.Icons.WARNING_AMBER, "danger"),
    AlertKind.NEW_STORE_EVENT: (ft.Icons.STOREFRONT_OUTLINED, "new"),
    AlertKind.STORE_EVENT_CHANGED: (ft.Icons.EDIT_CALENDAR_OUTLINED, "changed"),
    AlertKind.STORE_EVENT_CANCELLED: (ft.Icons.EVENT_BUSY_OUTLINED, "removed"),
    AlertKind.STORE_EVENT_REMOVED: (ft.Icons.EVENT_BUSY_OUTLINED, "removed"),
    AlertKind.STORE_REMINDER: (ft.Icons.ALARM, "soon"),
    AlertKind.STORE_REGISTRATION_OPENING: (ft.Icons.HOW_TO_REG_OUTLINED, "info"),
    AlertKind.AUTO_ENTRY: (ft.Icons.ALARM_ON, "new"),
    AlertKind.NEW_PRODUCT: (ft.Icons.NEW_RELEASES_OUTLINED, "new"),
    AlertKind.PRODUCT_CHANGED: (ft.Icons.EDIT_OUTLINED, "changed"),
    AlertKind.PRODUCT_RELEASE_SOON: (ft.Icons.ALARM, "soon"),
    AlertKind.PRODUCT_RELEASED: (ft.Icons.SHOPPING_BAG_OUTLINED, "info"),
}
"""Icon and colour of each kind; the summary, the test and kinds from a newer version get ``DEFAULT_ICON``."""
DEFAULT_ICON = (ft.Icons.NOTIFICATIONS_OUTLINED, None)
TEST_THREAD = "bounty-board-alerts-test"
MARK_THREAD = "bounty-board-alerts-read"


@dataclass(frozen=True)
class _Log:
    """The notification log as read from the database, with who each player ID in a delivery is."""

    records: list[NotificationRecord]
    names: dict[int, str]


class AlertsView:
    def __init__(self, page: ft.Page, services: AppServices, on_read=None) -> None:
        self._page = page
        self._s = services
        self._on_read = on_read
        self._records: list[NotificationRecord] = []
        self._names: dict[int, str] = {}
        """Who each player ID in a delivery is, read with the log."""
        self._open = set(services.settings.current.view.alerts.open)
        self._marking = False
        """Mark-all-read is being written: its button stays dimmed until it is."""
        self._loader = ViewLoader(page, "the alerts", self._read, self._show)
        self._list = ft.ListView(
            expand=True, spacing=8, padding=ft.Padding.only(right=12, bottom=20), controls=[tk.loading_state()]
        )
        self._mark_read = ft.TextButton(t("alerts.mark_all_read"), icon=ft.Icons.DONE_ALL, on_click=self._mark_all_read)
        self._test = ft.TextButton(t("alerts.send_test"), icon=ft.Icons.SEND, on_click=self._send_test)
        self.control = ft.Column([ft.Row([self._mark_read, self._test]), self._list], expand=True, spacing=8)

    def refresh(self) -> None:
        """Read the log again on a worker; the entries on screen stay until it arrives."""
        self._loader.request(None)

    def _read(self, _: None) -> _Log:
        return _Log(self._s.board.notifications(), player_names(self._s.players.all()))

    def _show(self, log: _Log) -> None:
        self._records, self._names = log.records, log.names
        self._render()
        self._page.update()

    def _render(self) -> None:
        if not self._loader.loaded:  # the loading state stays until the first read is shown
            return
        self._mark_read.disabled = self._marking or all(r.read for r in self._records)
        if not self._records:
            self._list.controls = [tk.empty_state(t("alerts.empty"), ft.Icons.NOTIFICATIONS_NONE)]
            return
        now = self._s.board.now()
        self._list.controls = [self._entry(r, now) for r in self._records]

    def save_into(self, s: Settings) -> None:
        """Copy the expanded entries into ``s`` (they are restored on the next start)."""
        s.view.alerts.open = remembered(self._open, [r.id for r in self._records] if self._loader.loaded else None)

    def _entry(self, r: NotificationRecord, now) -> ft.Container:
        kind = _kind(r.kind)
        icon, role = ICONS.get(kind, DEFAULT_ICON) if kind is not None else DEFAULT_ICON
        expanded = r.id in self._open
        header = ft.Row(
            [
                ft.Icon(icon, color=tk.color(role) if role else tk.MUTED),
                ft.Text(r.title, weight=ft.FontWeight.W_600 if not r.read else None, expand=True),
                *[_delivery_chip(d.channel, d.ok, d.error, self._names) for d in r.deliveries],
                ft.Text(relative_time(r.created_at, now), size=12, color=tk.MUTED, tooltip=local_stamp(r.created_at)),
                ft.IconButton(
                    ft.Icons.EXPAND_LESS if expanded else ft.Icons.EXPAND_MORE,
                    tooltip=t("alerts.hide_details" if expanded else "alerts.show_details"),
                    on_click=lambda _, rid=r.id: self._toggle(rid),
                ),
            ],
            spacing=8,
        )
        rows: list[ft.Control] = [header]
        if expanded:
            rows.append(ft.Text(r.body, size=13, selectable=True, font_family="Consolas"))
            if r.link:
                rows.append(
                    ft.TextButton(
                        t("alerts.open_link"),
                        icon=ft.Icons.OPEN_IN_NEW,
                        on_click=lambda _: tk.open_url(self._page, self._s.browsers, r.link),
                    )
                )
        return ft.Container(
            content=ft.Column(rows, spacing=6),
            bgcolor=ft.Colors.SURFACE_CONTAINER_LOW if r.read else ft.Colors.SURFACE_CONTAINER,
            border=ft.Border.all(1, ft.Colors.OUTLINE_VARIANT),
            border_radius=10,
            padding=12,
            on_click=lambda _: self._toggle(r.id),
        )

    def _toggle(self, notification_id: int) -> None:
        self._open ^= {notification_id}
        tk.save_settings(self._page, self._s.settings, self.save_into)
        self._render()
        self._page.update()

    def _mark_all_read(self, _) -> None:
        """Mark every alert read on a worker (the button is dimmed meanwhile); then say how many, and read again."""
        self._marking = True
        self._mark_read.disabled = True
        self._page.update()
        run_off_ui(self._page, MARK_THREAD, self._s.board.mark_all_read, self._marked)

    def _marked(self, count: int | None, error: Exception | None) -> None:
        self._marking = False
        if error is not None:
            tk.show_message(self._page, unexpected_text(error), error=True)
        else:
            assert count is not None  # run_off_ui gives the count when there is no error
            tk.show_message(self._page, tn("alerts.marked_read", count))
            if self._on_read:
                self._on_read()
        self._render()
        self._page.update()
        self.refresh()

    def _send_test(self, _) -> None:
        """Send the test away from the UI (SMTP and Telegram can take a while); the button is dimmed meanwhile."""
        self._test.disabled = True
        self._page.update()

        def work() -> tuple[DispatchResult, dict[int, str]]:
            return self._s.notification_setup.send_test(), player_names(self._s.players.all())

        def done(outcome: tuple[DispatchResult, dict[int, str]] | None, error: Exception | None) -> None:
            self._test.disabled = False
            if outcome is None:
                tk.show_message(self._page, unexpected_text(error), error=True)
            else:
                result, names = outcome
                show_test_result(self._page, result, t("alerts.no_channel"), names)
                self.refresh()
                if self._on_read:
                    self._on_read()
            self._page.update()

        run_off_ui(self._page, TEST_THREAD, work, done)


def _kind(value: str) -> AlertKind | None:
    try:
        return AlertKind(value)
    except ValueError:
        return None


def _delivery_chip(channel: str, ok: bool, error: str, names: dict[int, str]) -> ft.Container:
    return tk.badge(
        f"{channel_label(channel, names)} {'✓' if ok else '✗'}",
        None if ok else "danger",
        tooltip=t("alerts.delivered") if ok else error,
    )
