#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.249938
Revised: 2026/10/06 11:06:26.249938

Settings: store events from Bandai TCG+ (search radius, which ones alert,
favourite stores).
"""

import flet as ft

from bounty_board.application.services import AppServices
from bounty_board.domain.preferences import STORE_SEARCH_RADII_KM
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.settings.fields import int_setting, saver, section, switch_setting

MAX_RADIUS_KM = STORE_SEARCH_RADII_KM[-1]


def store_events_section(page: ft.Page, services: AppServices) -> ft.Container:
    settings = services.settings
    current = settings.current.stores
    favourites = ft.Row(spacing=6, wrap=True)

    def render_favourites() -> None:
        chosen = settings.current.stores.favourite_stores
        names = services.board.store_names() if chosen else {}
        favourites.controls = [
            ft.Chip(
                label=names.get(store_id, f"Store {store_id}"),
                leading=ft.Icon(ft.Icons.STAR, color=tk.color("accent")),
                on_delete=lambda _, store_id=store_id: remove(store_id),
                delete_icon_tooltip="Remove from favourites",
            )
            for store_id in chosen
        ] or [ft.Text("None yet: mark one with ☆ on the Stores tab.", size=12, color=tk.MUTED)]

    def remove(store_id: int) -> None:
        services.stores.toggle_favourite(store_id)
        render_favourites()
        page.update()

    render_favourites()
    numbers = ft.Row(
        [
            int_setting(
                "Search within", current.radius_km, 1, MAX_RADIUS_KM, saver(settings, "stores.radius_km"), "km"
            ),
            int_setting(
                "Alert within",
                current.alert_radius_km,
                0,
                MAX_RADIUS_KM,
                saver(settings, "stores.alert_radius_km"),
                "km",
            ),
            int_setting(
                "Remind before", current.remind_days_before, 0, 14, saver(settings, "stores.remind_days_before"), "days"
            ),
        ],
        wrap=True,
        spacing=12,
    )
    return section(
        "Store events",
        switch_setting("Look up store events near home", current.enabled, saver(settings, "stores.enabled")),
        switch_setting(
            "Alert about new store events",
            settings.current.alerts.new_store_events,
            saver(settings, "alerts.new_store_events"),
        ),
        numbers,
        ft.Text("Favourite stores (their events always alert)", size=13),
        favourites,
        note=(
            "Store tournaments from Bandai TCG+, around your home location. Events within the alert radius "
            "(0 = favourites only) send alerts; changes, cancellations, reminders and registration openings "
            "follow the switches under Alerts."
        ),
    )
