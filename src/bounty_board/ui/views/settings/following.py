#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.769596
Revised: 2026/10/07 10:04:01.054283

Settings: what to follow (regions, event keywords) and which alerts to get.
"""

import flet as ft

from bounty_board.application.services import AppServices
from bounty_board.domain.events import TOURNAMENT_TYPES
from bounty_board.domain.preferences import ALL_REGIONS, KNOWN_REGIONS
from bounty_board.i18n import label, t
from bounty_board.ui.formatting import parse_keywords
from bounty_board.ui.views.settings.fields import int_setting, saver, section, switch_setting, text_setting

ALERT_TOGGLES = ("new_events", "new_regionals", "changes", "removals", "reminders", "registration_opening")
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

        settings.update(change)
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


def alerts_section(page: ft.Page, services: AppServices) -> ft.Container:
    settings = services.settings
    current = settings.current
    types = ft.Row(spacing=6, wrap=True)

    def render_types() -> None:
        chosen = settings.current.alerts.tournament_types
        types.controls = [
            ft.Chip(label=t, selected=t in chosen, on_select=lambda _, t=t: toggle_type(t)) for t in TOURNAMENT_TYPES
        ]

    def toggle_type(kind: str) -> None:
        def change(s) -> None:
            chosen = s.alerts.tournament_types
            s.alerts.tournament_types = [t for t in chosen if t != kind] if kind in chosen else [*chosen, kind]

        settings.update(change)
        render_types()
        page.update()

    render_types()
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
        types,
        ft.Column(toggles, spacing=4),
        numbers,
        note=t("settings.alerts.note"),
    )
