#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.249938
Revised: 2026/11/15 00:18:02.213756

Settings: store events from Bandai TCG+ (search radius, alert radius,
favourite stores). Which store event types alert is under Alerts. A new
search radius is the default again on the Stores tab too, which can pick
another one for a while.
"""

import flet as ft

from bounty_board.application.services import AppServices
from bounty_board.domain.preferences import MAX_STORE_RADIUS_KM, Settings
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.loader import ViewLoader
from bounty_board.ui.views.settings.fields import int_setting, saver, section, switch_setting
from bounty_board.ui.views.store_bits import toggle_favourite_store


def store_events_section(page: ft.Page, services: AppServices) -> ft.Container:
    settings = services.settings
    current = settings.current.stores
    favourites = ft.Row(spacing=6, wrap=True)
    known: dict[int, str] = {}
    """The favourites' names as last read: the chips show at once with these, and the names read later replace them.
    The row keeps its height either way, so nothing below it moves while the names come in."""
    built = False
    """Whether the section is on the page: before that the row is filled but not updated."""

    def read_names(chosen: tuple[int, ...]) -> dict[int, str]:
        return services.board.store_names() if chosen else {}

    def fill() -> None:
        chosen = settings.current.stores.favourite_stores
        favourites.controls = [
            ft.Chip(
                label=known.get(store_id) or t("settings.stores.store_id", id=store_id),
                leading=ft.Icon(ft.Icons.STAR, color=tk.color("accent")),
                on_delete=lambda _, store_id=store_id: remove(store_id),
                delete_icon_tooltip=t("settings.stores.remove_favourite"),
            )
            for store_id in chosen
        ] or [ft.Text(t("settings.stores.none"), size=12, color=tk.MUTED)]

    def render_favourites() -> None:
        """Fill the row now, and read the favourites' names on a worker to label them."""
        fill()
        if built:
            favourites.update()
        names.request(tuple(settings.current.stores.favourite_stores))

    def show_favourites(found: dict[int, str]) -> None:
        known.update(found)
        fill()
        if built:  # only the row: a page-wide update would close a menu the user has open
            favourites.update()

    names = ViewLoader(page, "the favourite stores", read_names, show_favourites)

    def remove(store_id: int) -> None:
        if toggle_favourite_store(page, services, store_id):
            render_favourites()

    def save_radius(km: int) -> None:
        def change(s: Settings) -> None:
            s.stores.radius_km = km
            s.view.stores.radius_km = None  # the Stores tab follows the new default

        tk.update_settings(settings, change)  # a failed save is shown by the number field

    km = t("unit.km", value="").strip()  # the unit alone, as the number fields' suffix
    render_favourites()
    built = True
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
