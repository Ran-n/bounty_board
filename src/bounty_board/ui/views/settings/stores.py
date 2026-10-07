#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.249938
Revised: 2026/10/07 10:04:01.199333

Settings: store events from Bandai TCG+ (search radius, which ones alert,
favourite stores).
"""

import flet as ft

from bounty_board.application.services import AppServices
from bounty_board.domain.preferences import STORE_SEARCH_RADII_KM
from bounty_board.i18n import t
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
                label=names.get(store_id) or t("settings.stores.store_id", id=store_id),
                leading=ft.Icon(ft.Icons.STAR, color=tk.color("accent")),
                on_delete=lambda _, store_id=store_id: remove(store_id),
                delete_icon_tooltip=t("settings.stores.remove_favourite"),
            )
            for store_id in chosen
        ] or [
            ft.Text(
                t("settings.stores.none"),
                size=12,
                color=tk.MUTED,
            )
        ]

    def remove(store_id: int) -> None:
        services.stores.toggle_favourite(store_id)
        render_favourites()
        page.update()

    render_favourites()
    numbers = ft.Row(
        [
            int_setting(
                t("settings.stores.search_within"),
                current.radius_km,
                1,
                MAX_RADIUS_KM,
                saver(settings, "stores.radius_km"),
                "km",
            ),
            int_setting(
                t("settings.stores.alert_within"),
                current.alert_radius_km,
                0,
                MAX_RADIUS_KM,
                saver(settings, "stores.alert_radius_km"),
                "km",
            ),
            int_setting(
                t("settings.remind_before"),
                current.remind_days_before,
                0,
                14,
                saver(settings, "stores.remind_days_before"),
                t("unit.days"),
            ),
        ],
        wrap=True,
        spacing=12,
    )
    return section(
        t("settings.stores.title"),
        switch_setting(t("settings.stores.enabled"), current.enabled, saver(settings, "stores.enabled")),
        switch_setting(
            t("settings.stores.alert_new"),
            settings.current.alerts.new_store_events,
            saver(settings, "alerts.new_store_events"),
        ),
        numbers,
        ft.Text(t("settings.stores.favourites"), size=13),
        favourites,
        note=t("settings.stores.note"),
    )
