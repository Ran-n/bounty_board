#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.603426
Revised: 2026/11/15 02:47:42.308444

App frame: navigation rail, header with check status, "Check now" and
"Hide to tray" (plus "Version X is out" while a new version is offered: it
opens Settings at Updates), and the active tab. Refreshes when the scheduler reports new data. The open tab
and every tab's filters are remembered between runs.

A tab stays in the page once opened and is only hidden when another is
picked: swapping tabs out made the window receive and build the whole tab
again on every visit, which took seconds on the bigger ones. A hidden tab
is isolated, so the page updates every click and keystroke make skip it
instead of diffing every tab ever opened.

The shell owns the page's one keyboard handler and hands each key to the
tab shown, when it takes keys (``TakesKeys``): a tab setting the page's
handler itself would silently replace another's.
"""

import datetime as dt
import logging
from collections.abc import Callable
from dataclasses import dataclass
from typing import Protocol, runtime_checkable

import flet as ft

from bounty_board.application.board import RegionalView, StoreEventView
from bounty_board.application.ports.store import RunRecord
from bounty_board.application.services import AppServices
from bounty_board.domain.preferences import Settings
from bounty_board.i18n import t, tn
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import maps_link, relative_time, shorten
from bounty_board.ui.loader import ViewLoader
from bounty_board.ui.views.alerts import AlertsView
from bounty_board.ui.views.events import EventsView
from bounty_board.ui.views.map import MapView
from bounty_board.ui.views.players import PlayersView
from bounty_board.ui.views.products import ProductsView
from bounty_board.ui.views.regionals import RegionalsView
from bounty_board.ui.views.settings import SettingsView
from bounty_board.ui.views.settings.updates import UpdateActions
from bounty_board.ui.views.stores import StoresView

logger = logging.getLogger("bounty_board.ui.shell")


@runtime_checkable
class TakesKeys(Protocol):
    """A tab that acts on keys pressed while it is shown."""

    def on_key(self, e: ft.KeyboardEvent) -> bool:
        """Act on the key; whether it was taken."""
        ...


TAB_IDS = ("regionals", "stores", "events", "products", "map", "players", "alerts", "settings")
"""Saved as the open tab; "regionals" is the Tournaments tab (its id predates the other types)."""
ALERTS_TAB = TAB_IDS.index("alerts")
SETTINGS_TAB = TAB_IDS.index("settings")
MAP_TAB = TAB_IDS.index("map")
HIDE_BUTTON_SIZE = 32
"""The Hide to tray button's side, the height of the Check now button beside it."""
STATUS_LENGTH = 120
"""Characters of a failed check's error the header shows."""
EDITED_IN_PLACE = {TAB_IDS.index("players"), SETTINGS_TAB}
"""Tabs left alone by background refreshes, so a field being typed in is never replaced."""


@dataclass(frozen=True)
class _Log:
    """What the header reads from the database: the last check and how many alerts are unread."""

    last_run: RunRecord | None
    unread: int
    now: dt.datetime


class Shell:
    def __init__(
        self,
        page: ft.Page,
        services: AppServices,
        on_hide: Callable[[], None] | None = None,
        on_quit: Callable[[], bool] = lambda: False,
    ) -> None:
        """``on_hide`` hides the window to the tray; without it (tests, previews) the header has no such button.
        ``on_quit`` quits the app the clean way (Restart to update)."""
        self._page = page
        self._s = services
        self._actions = UpdateActions(page, services, on_quit, on_change=self.refresh_status)
        page.on_keyboard_event = self._on_key
        self._map = MapView(page, services)
        self._tabs = [
            (
                t("tab.tournaments"),
                ft.Icons.EMOJI_EVENTS_OUTLINED,
                RegionalsView(page, services, show_on_map=self.show_on_map),
            ),
            (
                t("tab.stores"),
                ft.Icons.STOREFRONT_OUTLINED,
                StoresView(page, services, show_on_map=self.show_store_on_map),
            ),
            (t("tab.events"), ft.Icons.VIEW_MODULE_OUTLINED, EventsView(page, services)),
            (t("tab.products"), ft.Icons.INVENTORY_2_OUTLINED, ProductsView(page, services)),
            (t("tab.map"), ft.Icons.MAP_OUTLINED, self._map),
            (t("tab.players"), ft.Icons.GROUP_OUTLINED, PlayersView(page, services)),
            (t("tab.alerts"), ft.Icons.NOTIFICATIONS_OUTLINED, AlertsView(page, services, on_read=self.refresh_status)),
            (
                t("tab.settings"),
                ft.Icons.SETTINGS_OUTLINED,
                SettingsView(page, services, pick_home_on_map=self.pick_home_on_map, actions=self._actions),
            ),
        ]
        saved_tab = services.settings.current.view.tab
        self._index = TAB_IDS.index(saved_tab) if saved_tab in TAB_IDS else 0
        self._rail = ft.NavigationRail(
            selected_index=self._index,
            label_type=ft.NavigationRailLabelType.ALL,
            min_width=88,
            on_change=self._navigate,
            destinations=[ft.NavigationRailDestination(icon=icon, label=label) for label, icon, _ in self._tabs],
        )
        self._title = ft.Text(size=22, weight=ft.FontWeight.BOLD)
        self._status = ft.Text(size=12, color=tk.MUTED)
        self._spinner = ft.ProgressRing(width=16, height=16, stroke_width=2, visible=False)
        self._check = ft.FilledButton(t("shell.check_now"), icon=ft.Icons.REFRESH, on_click=lambda _: self.check_now())
        self._update = ft.TextButton(icon=ft.Icons.SYSTEM_UPDATE, visible=False, on_click=self._on_update_click)
        self._content = ft.Column(expand=True, spacing=0)
        self._mounted: dict[int, ft.Container] = {}
        self._log: _Log | None = None
        """The header's database figures, as last read; ``None`` until the first read has been shown."""
        self._log_loader = ViewLoader(page, "the check log", self._read_log, self._show_log)
        hide: list[ft.Control] = []
        if on_hide is not None:  # icon-only and muted: a secondary action beside the primary Check now
            hide.append(
                ft.IconButton(
                    ft.Icons.SOUTH_EAST,
                    icon_color=tk.MUTED,
                    icon_size=20,
                    # as tall as Check now, so the header (and every tab under it) keeps its height
                    size_constraints=ft.BoxConstraints(min_width=HIDE_BUTTON_SIZE, min_height=HIDE_BUTTON_SIZE),
                    padding=ft.Padding.all(6),
                    visual_density=ft.VisualDensity.COMPACT,
                    tooltip=t("shell.hide_to_tray_tip"),
                    on_click=lambda _: on_hide(),
                )
            )
        header = ft.Row(
            [self._title, ft.Container(expand=True), self._update, self._spinner, self._status, self._check, *hide],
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
        self._show_tab(self._index)

    def save_into(self, s: Settings) -> None:
        """Copy the open tab and every tab's filters into ``s``."""
        s.view.tab = TAB_IDS[self._index]
        for _, _, view in self._tabs:
            save = getattr(view, "save_into", None)
            if save is not None:
                save(s)

    def show_on_map(self, v: RegionalView) -> None:
        """Map tab focused on ``v``; Google Maps when the venue couldn't be placed."""
        if v.coordinates is None:
            tk.show_message(self._page, t("shell.venue_not_on_map"))
            tk.open_url(self._page, self._s.browsers, maps_link(v.regional.venue))
            return
        self._map.focus(v.id)
        self._open_map()

    def pick_home_on_map(self) -> None:
        """Map tab in picking mode: the next click on the map sets home."""
        self._map.start_picking()
        self._open_map()

    def _open_map(self) -> None:
        self._rail.selected_index = MAP_TAB
        self._show_tab(MAP_TAB)
        tk.save_settings(self._page, self._s.settings, lambda s: setattr(s.view, "tab", TAB_IDS[MAP_TAB]))
        self._page.update()

    def show_store_on_map(self, v: StoreEventView) -> None:
        """Map tab focused on the store of ``v``; Google Maps when TCG+ gave no coordinates."""
        if v.event.coordinates is None:
            tk.show_message(self._page, t("shell.store_not_on_map"))
            tk.open_url(self._page, self._s.browsers, maps_link(v.event.address))
            return
        self._map.focus_store(v.event.store_id)
        self._open_map()

    def open_updates(self) -> None:
        """Settings tab, scrolled to its Updates section."""
        self._rail.selected_index = SETTINGS_TAB
        self._show_tab(SETTINGS_TAB)
        tk.save_settings(self._page, self._s.settings, lambda s: setattr(s.view, "tab", TAB_IDS[SETTINGS_TAB]))
        self._page.update()
        self._page.run_task(self._settings_view.scroll_to_updates)

    def _on_update_click(self, _) -> None:
        """Install, or Restart to update, straight from the header when the app can; else open Settings at
        Updates (release notes, and why an install failed)."""
        logger.info("new-version notice clicked")
        if not self._actions.act_from_header():
            self.open_updates()

    @property
    def _settings_view(self) -> SettingsView:
        return self._tabs[SETTINGS_TAB][2]

    def check_now(self) -> None:
        logger.info("check requested from the UI")
        self._s.scheduler.checking = True  # first: a check that ends at once must have the last word
        self._s.scheduler.trigger_check()
        self.refresh_status()
        self._page.update()

    def refresh(self) -> None:
        """Re-read data for the visible tab (Players and Settings are left alone so edits in progress survive)."""
        if self._index not in EDITED_IN_PLACE:
            self._tabs[self._index][2].refresh()
        self.refresh_status()

    def rerender(self) -> None:
        """Rebuild the visible tab, Settings included (used after a theme change)."""
        self._show_tab(self._index)

    def refresh_status(self) -> None:
        """The header's status, badge and update notice: the scheduler's state as it is now, the check log's figures
        as last read, which are read again on a worker and shown when they arrive."""
        self._apply_status()
        self._log_loader.request(None)

    def _read_log(self, _: None) -> _Log:
        board = self._s.board
        return _Log(board.last_run(), board.unread_count(), board.now())

    def _show_log(self, log: _Log) -> None:
        self._log = log
        self._apply_status()
        self._page.update()

    def _apply_status(self) -> None:
        scheduler = self._s.scheduler
        self._spinner.visible = scheduler.checking or scheduler.checking_products or scheduler.checking_stores
        self._check.disabled = scheduler.checking
        self._status.color = tk.MUTED
        if scheduler.checking:
            self._status.value = t("shell.checking")
        elif scheduler.checking_products:
            self._status.value = t("products.checking")
        elif scheduler.checking_stores:
            self._status.value = t("stores.searching")
        elif scheduler.last_error:
            self._status.value = t("shell.background_error", error=scheduler.last_error)
            self._status.color = tk.color("danger")
        else:
            self._status.value, self._status.color = self._last_run_text()
        self._refresh_update_notice()
        unread = self._log.unread if self._log is not None else 0
        self._rail.destinations[ALERTS_TAB].icon = ft.Icon(
            ft.Icons.NOTIFICATIONS_OUTLINED, badge=ft.Badge(label=str(unread)) if unread else None
        )

    def _refresh_update_notice(self) -> None:
        """The header's notice while a new version is offered or being installed; the Updates section follows."""
        label = self._actions.header_label()
        self._update.visible = label is not None
        if label is not None:
            self._update.content = label
            self._update.disabled = self._s.installs.state.busy
            self._update.style = tk.accent_text_button()  # here, not once: the theme may have changed since
        self._actions.tell_failure()
        self._settings_view.refresh_updates()

    def _last_run_text(self) -> tuple[str, str]:
        if self._log is None:  # not read yet: nothing to say
            return "", tk.MUTED
        run = self._log.last_run
        if run is None or run.outcome is None:
            return t("shell.not_checked"), tk.MUTED
        ago = relative_time(run.started_at, self._log.now)
        if not run.outcome.ok:
            return t("shell.check_failed", ago=ago, error=shorten(run.outcome.error, STATUS_LENGTH)), tk.color("danger")
        parts = [
            t("shell.checked", ago=ago),
            tn("count.events", run.outcome.pages_found),
            tn("count.tournaments", run.outcome.regionals_found),
        ]
        if run.outcome.store_events_found:
            parts.append(tn("count.store_events", run.outcome.store_events_found))
        if run.outcome.error:
            return " · ".join([*parts, t("shell.some_failed")]), tk.color("changed")
        text = " · ".join(parts)
        return text, tk.MUTED

    def _on_key(self, e: ft.KeyboardEvent) -> None:
        """A key pressed anywhere in the window goes to the tab shown, if it takes keys."""
        view = self._tabs[self._index][2]
        if isinstance(view, TakesKeys) and view.on_key(e):
            logger.debug("key %s taken by the %s tab", e.key, TAB_IDS[self._index])
            self._page.update()

    def _navigate(self, e) -> None:
        self._show_tab(int(e.control.selected_index))
        tk.save_settings(self._page, self._s.settings, lambda s: setattr(s.view, "tab", TAB_IDS[self._index]))
        self._page.update()

    def _show_tab(self, index: int) -> None:
        self._index = index
        label, _, view = self._tabs[index]
        self._title.value = label
        view.refresh()
        if index not in self._mounted:
            self._mounted[index] = ft.Container(view.control, expand=True)
            self._content.controls.append(self._mounted[index])
        for i, holder in self._mounted.items():
            holder.visible = i == index
            # Flet diffs the whole page on every update; an isolated holder is skipped, so hidden tabs cost
            # nothing. What changes in one meanwhile is still tracked and goes out once it is shown again.
            # Flet has no public setter for the flag; its own is_isolated() reads the private one set here.
            holder._isolated = i != index  # pyright: ignore[reportAttributeAccessIssue]  # Flet's own flag
        self.refresh_status()
