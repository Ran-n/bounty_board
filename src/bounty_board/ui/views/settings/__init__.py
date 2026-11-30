#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.917188
Revised: 2026/11/15 00:18:00.746171

Settings tab: every preference, edited in place. Sections run from where
you are and what you follow, to what alerts and how it reaches you, to the
app itself, and its updates (the header's new-version notice scrolls there).
"""

from collections.abc import Callable

import flet as ft

from bounty_board.application.services import AppServices
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.licence import licence_lines
from bounty_board.ui.views.settings.appearance import appearance_section
from bounty_board.ui.views.settings.channels import channels_section
from bounty_board.ui.views.settings.fields import section
from bounty_board.ui.views.settings.following import alerts_section, following_section
from bounty_board.ui.views.settings.place_system import home_section, system_section
from bounty_board.ui.views.settings.stores import store_events_section
from bounty_board.ui.views.settings.updates import UPDATES_KEY, UpdateActions, UpdatesSection


class SettingsView:
    def __init__(
        self,
        page: ft.Page,
        services: AppServices,
        pick_home_on_map: Callable[[], None] | None = None,
        actions: UpdateActions | None = None,
    ) -> None:
        """``pick_home_on_map`` opens the Map tab to click home; without it (no map tab) there is no such button.
        ``actions`` are the update buttons the header shares (without it, none that quits the app)."""
        self._page = page
        self._s = services
        self._pick_home_on_map = pick_home_on_map
        self._actions = actions or UpdateActions(page, services)
        self._updates: UpdatesSection | None = None
        self._updates_holder = ft.Container(key=UPDATES_KEY)
        """Kept across rebuilds (see ``UPDATES_KEY``); only its content is replaced."""
        self._body = ft.Column(
            spacing=14, scroll=ft.ScrollMode.AUTO, expand=True, horizontal_alignment=ft.CrossAxisAlignment.STRETCH
        )
        self.control = ft.Container(self._body, expand=True, padding=ft.Padding.only(right=12, bottom=20))

    def refresh(self) -> None:
        """Rebuilt only when the tab is opened, so a field being edited is never replaced under the cursor."""
        page, s = self._page, self._s
        warning = s.settings.load_error
        self._updates = UpdatesSection(page, s, self._actions)
        self._updates_holder.content = self._updates.control
        self._body.controls = [
            *([ft.Text(warning, color=tk.color("danger"))] if warning else []),
            home_section(page, s, self._pick_home_on_map),
            following_section(page, s),
            store_events_section(page, s),
            alerts_section(page, s),
            channels_section(page, s),
            section(t("licence.settings.title"), *licence_lines(s)),
            appearance_section(s),
            system_section(page, s),
            self._updates_holder,
        ]

    def refresh_updates(self) -> None:
        """Redraw only the Updates section (a check ended in the background); the rest keeps what is being typed."""
        if self._updates is not None:
            self._updates.render()

    async def scroll_to_updates(self) -> None:
        await self._body.scroll_to(scroll_key=UPDATES_KEY, duration=300)
