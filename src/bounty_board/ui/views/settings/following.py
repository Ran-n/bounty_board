#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.769596
Revised: 2026/10/05 11:14:44.031382

Settings: what to follow (regions, event keywords) and which alerts to get.
"""

import flet as ft

from bounty_board.application.services import AppServices
from bounty_board.domain.events import TOURNAMENT_TYPES
from bounty_board.domain.preferences import ALL_REGIONS, KNOWN_REGIONS
from bounty_board.ui.formatting import parse_keywords
from bounty_board.ui.views.settings.fields import int_setting, saver, section, switch_setting, text_setting

ALERT_TOGGLES = (
    ("new_events", "New event pages"),
    ("new_regionals", "New tournaments in my regions"),
    ("changes", "Changed dates, venues or links"),
    ("removals", "Cancelled or removed events"),
    ("reminders", "Reminder before a Regional"),
    ("registration_opening", "Registration opening"),
)


def following_section(page: ft.Page, services: AppServices) -> ft.Container:
    settings = services.settings
    chips = ft.Row(spacing=6, wrap=True)

    def render() -> None:
        regions = settings.current.regions
        everything = ALL_REGIONS in regions
        chips.controls = [ft.Chip(label="All regions", selected=everything, on_select=lambda _: toggle(ALL_REGIONS))]
        chips.controls += [
            ft.Chip(
                label=r, selected=everything or r in regions, disabled=everything, on_select=lambda _, r=r: toggle(r)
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
        "Following",
        chips,
        text_setting(
            "Event keywords",
            ", ".join(settings.current.event_keywords),
            lambda text: save_keywords(parse_keywords(text)),
            hint="e.g. treasure, regional, fest (empty = every new event)",
            width=520,
        ),
        note="Regions filter Regional alerts. Keywords filter alerts about new event pages.",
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
        switch_setting(label, getattr(current.alerts, attr), saver(settings, f"alerts.{attr}"))
        for attr, label in ALERT_TOGGLES
    ]
    numbers = ft.Row(
        [
            int_setting(
                "Remind before", current.remind_days_before, 0, 90, saver(settings, "remind_days_before"), "days"
            ),
            int_setting(
                "Registration heads-up",
                current.registration_lead_minutes,
                0,
                1440,
                saver(settings, "registration_lead_minutes"),
                "min",
            ),
            int_setting(
                "Check every", current.check_interval_hours, 1, 48, saver(settings, "check_interval_hours"), "h"
            ),
        ],
        wrap=True,
        spacing=12,
    )
    return section(
        "Alerts",
        ft.Text("Tournament types that alert you", size=13),
        types,
        ft.Column(toggles, spacing=4),
        numbers,
        note="Types left off still show in the app and on the map; they just don't send alerts.",
    )
