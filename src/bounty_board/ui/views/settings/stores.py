#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.249938
Revised: 2026/11/02 08:41:05.676201

Settings: store events from Bandai TCG+ (search radius, alert radius,
favourite stores). Which store event types alert is under Alerts. A new
search radius is the default again on the Stores tab too, which can pick
another one for a while.
"""

import logging

import flet as ft

from bounty_board.application.failures import os_failure_text
from bounty_board.application.services import AppServices
from bounty_board.domain.preferences import MAX_STORE_RADIUS_KM, Settings
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.settings.fields import int_setting, saver, section, switch_setting

logger = logging.getLogger("bounty_board.ui.views.settings.stores")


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
        try:
            services.stores.toggle_favourite(store_id)
        except OSError as ex:
            logger.error("removing favourite store %d failed: %s", store_id, ex)
            tk.show_message(page, t("settings.save_error", error=os_failure_text(ex)), error=True)
            return
        render_favourites()
        page.update()

    def save_radius(km: int) -> None:
        def change(s: Settings) -> None:
            s.stores.radius_km = km
            s.view.stores.radius_km = None  # the Stores tab follows the new default

        tk.update_settings(settings, change)  # a failed save is shown by the number field

    km = t("unit.km", value="").strip()  # the unit alone, as the number fields' suffix
    render_favourites()
    numbers = ft.Row(
        [
            int_setting(
                t("settings.stores.search_within"),
                current.radius_km,
                1,
                MAX_STORE_RADIUS_KM,
                save_radius,
                km,
            ),
            int_setting(
                t("settings.stores.alert_within"),
                current.alert_radius_km,
                0,
                MAX_STORE_RADIUS_KM,
                saver(settings, "stores.alert_radius_km"),
                km,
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
        numbers,
        ft.Text(t("settings.stores.favourites"), size=13),
        favourites,
        note=t("settings.stores.note"),
    )
