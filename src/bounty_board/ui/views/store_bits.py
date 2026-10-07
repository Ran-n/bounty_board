#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 08:42:49.524702
Revised: 2026/10/07 10:04:00.699478

Pieces shared by the Stores tab and the Map tab's store panel.
"""

from collections.abc import Callable

import flet as ft

from bounty_board.domain.store_events import StoreEvent, fee_text
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk


def favourite_store_button(favourite: bool, on_click: Callable[[], None]) -> ft.Control:
    """Labelled toggle that says it is about the store, not one of its events."""
    if favourite:
        return ft.FilledTonalButton(
            t("stores.favourite"),
            icon=ft.Icons.STAR,
            icon_color=tk.color("accent"),
            tooltip=t("stores.favourite_tip"),
            on_click=lambda _: on_click(),
        )
    return ft.OutlinedButton(
        t("stores.add_favourite"),
        icon=ft.Icons.STAR_BORDER,
        tooltip=t("stores.add_favourite_tip"),
        on_click=lambda _: on_click(),
    )


def store_badges(e: StoreEvent) -> list[ft.Control]:
    """Entry fee, places and lottery badges of one store event."""
    out: list[ft.Control] = []
    fee = fee_text(e.entry_fee)
    if fee:
        free = e.entry_fee is not None and e.entry_fee.amount_minor == 0
        out.append(tk.badge(fee if free else t("badge.entry", price=fee), tooltip=t("badge.entry_fee")))
    if e.capacity is not None:
        out.append(tk.badge(t("badge.places", count=e.capacity), tooltip=t("badge.max_players")))
    if e.lottery:
        out.append(tk.badge(t("badge.lottery"), "info", t("badge.lottery_tip")))
    return out
