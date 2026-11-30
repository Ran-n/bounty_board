#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.769596
Revised: 2026/11/15 21:50:47.848883

Settings: what to follow (regions, event keywords) and which alerts to get
(tournament and store event types, switches, timings).
"""

from collections.abc import Callable, Sequence

import flet as ft

from bounty_board.application.services import AppServices
from bounty_board.domain.events import TOURNAMENT_TYPES
from bounty_board.domain.preferences import ALL_REGIONS, KNOWN_REGIONS, Settings
from bounty_board.domain.store_event_kinds import ALL_STORE_EVENT_KINDS
from bounty_board.i18n import label, t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import parse_keywords
from bounty_board.ui.views.settings.fields import int_setting, saver, section, switch_grid, switch_setting, text_setting
from bounty_board.ui.views.stores import kind_label

ALERT_TOGGLES = (
    "new_events",
    "new_regionals",
    "new_products",
    "product_releases",
    "new_store_events",
    "changes",
    "removals",
    "ended",
    "reminders",
    "reminders_entered_only",
    "registration_opening",
)
"""Alert switches; each is labelled by ``settings.alerts.<name>`` in the catalog."""


def following_section(page: ft.Page, services: AppServices) -> ft.Container:
    settings = services.settings
    chips = ft.Row(spacing=6, wrap=True)

    def render() -> None:
        regions = settings.current.regions
        everything = ALL_REGIONS in regions
        chips.controls = [
            ft.Chip(
                label=t("settings.following.all_regions"), selected=everything, on_select=lambda _: toggle(ALL_REGIONS)
            )
        ]
        chips.controls += [
            ft.Chip(
                label=label("region", r),
                selected=everything or r in regions,
                disabled=everything,
                on_select=lambda _, r=r: toggle(r),
            )
            for r in KNOWN_REGIONS
        ]

    def toggle(region: str) -> None:
        def change(s) -> None:
            if region == ALL_REGIONS:
                s.regions = ["Europe"] if ALL_REGIONS in s.regions else [ALL_REGIONS]
            elif region in s.regions:
                s.regions = [r for r in s.regions if r != region] or ["Europe"]
            else:
                s.regions = [*s.regions, region]

        tk.save_settings(page, settings, change)  # a failed save is shown; the chips redraw as saved
        render()
        page.update()

    save_keywords = saver(settings, "event_keywords")

    render()
    return section(
        t("settings.following.title"),
        chips,
        text_setting(
            t("settings.following.keywords"),
            ", ".join(settings.current.event_keywords),
            lambda text: save_keywords(parse_keywords(text)),
            hint=t("settings.following.keywords_hint"),
            width=520,
        ),
        note=t("settings.following.note"),
    )


def type_chips(
    page: ft.Page,
    services: AppServices,
    options: Sequence[str],
    chosen_list: Callable[[Settings], list[str]],
    save: Callable[[Settings, list[str]], None],
    shown: Callable[[str], str] = str,
) -> ft.Row:
    """One chip per option, selected when it is in ``chosen_list``; clicking one adds or removes it and saves."""
    settings = services.settings
    row = ft.Row(spacing=6, wrap=True)

    def render() -> None:
        chosen = chosen_list(settings.current)
        row.controls = [
            ft.Chip(label=shown(o), selected=o in chosen, on_select=lambda _, o=o: toggle(o)) for o in options
        ]

    def toggle(option: str) -> None:
        def change(s: Settings) -> None:
            chosen = chosen_list(s)
            save(s, [o for o in chosen if o != option] if option in chosen else [*chosen, option])

        tk.save_settings(page, settings, change)  # a failed save is shown; the chips redraw as saved
        render()
        page.update()

    render()
    return row


def alerts_section(page: ft.Page, services: AppServices) -> ft.Container:
    settings = services.settings
    current = settings.current
    tournament_types = type_chips(
        page,
        services,
        TOURNAMENT_TYPES,
        lambda s: s.alerts.tournament_types,
        lambda s, chosen: setattr(s.alerts, "tournament_types", chosen),
    )
    store_types = type_chips(
        page,
        services,
        ALL_STORE_EVENT_KINDS,
        lambda s: s.stores.alert_kinds,
        lambda s, chosen: setattr(s.stores, "alert_kinds", chosen),
        kind_label,
    )
    toggles = [
        switch_setting(t(f"settings.alerts.{attr}"), getattr(current.alerts, attr), saver(settings, f"alerts.{attr}"))
        for attr in ALERT_TOGGLES
    ]
    numbers = ft.Row(
        [
            int_setting(
                t("settings.remind_before"),
                current.remind_days_before,
                0,
                90,
                saver(settings, "remind_days_before"),
                t("unit.days"),
            ),
            int_setting(
                t("settings.alerts.release_remind_before"),
                current.release_remind_days_before,
                0,
                30,
                saver(settings, "release_remind_days_before"),
                t("unit.days"),
            ),
            int_setting(
                t("settings.alerts.heads_up"),
                current.registration_lead_minutes,
                0,
                1440,
                saver(settings, "registration_lead_minutes"),
                t("unit.min"),
            ),
            int_setting(
                t("settings.alerts.check_every"),
                current.check_interval_hours,
                1,
                48,
                saver(settings, "check_interval_hours"),
                t("unit.hours"),
            ),
        ],
        wrap=True,
        spacing=12,
    )
    return section(
        t("settings.alerts.title"),
        ft.Text(t("settings.alerts.types"), size=13),
        tournament_types,
        ft.Text(t("settings.alerts.store_types"), size=13),
        store_types,
        switch_grid(toggles),
        numbers,
        note=t("settings.alerts.note"),
    )
