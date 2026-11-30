#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 08:42:49.524702
Revised: 2026/11/15 00:18:03.013265

Pieces shared by the Stores tab and the Map tab's store panel.
"""

import logging
from collections.abc import Callable

import flet as ft

from bounty_board.application.failures import os_failure_text
from bounty_board.application.services import AppServices
from bounty_board.domain.store_event_details import StoreEventDetails
from bounty_board.domain.store_events import StoreEvent, fee_text
from bounty_board.i18n import format_date, t, tn
from bounty_board.ui import toolkit as tk

logger = logging.getLogger("bounty_board.ui.views.store_bits")


def toggle_favourite_store(page: ft.Page, services: AppServices, store_id: int) -> bool:
    """Add the store to the favourites, or take it out; ``False``, with the reason shown, when the settings
    couldn't be saved."""
    try:
        services.stores.toggle_favourite(store_id)
    except OSError as ex:
        logger.error("toggling favourite store %d failed: %s", store_id, ex)
        tk.show_message(page, t("settings.save_error", error=os_failure_text(ex)), error=True)
        return False
    return True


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


def store_badges(e: StoreEvent, read: StoreEventDetails | None = None, problem: str | None = None) -> list[ft.Control]:
    """Entry fee, players or places, and lottery badges of one store event.

    With its TCG+ page ``read``, the places badge says how many players are in out of them ("7 / 16 players"),
    red once the event is full; until then, or when the page couldn't be read (``problem``, in the tooltip),
    it says the places alone.
    """
    out: list[ft.Control] = []
    fee = fee_text(e.entry_fee)
    if fee:
        free = e.entry_fee is not None and e.entry_fee.amount_minor == 0
        out.append(tk.badge(fee if free else t("badge.entry", price=fee), tooltip=t("badge.entry_fee")))
    if read is not None:
        out.append(_players_badge(read))
    elif e.capacity is not None:
        tip = t("badge.players_failed", error=problem) if problem else t("badge.max_players")
        out.append(tk.badge(t("badge.places", count=e.capacity), tooltip=tip))
    if e.lottery:
        out.append(tk.badge(t("badge.lottery"), "info", t("badge.lottery_tip")))
    return out


def _players_badge(read: StoreEventDetails) -> ft.Control:
    """How many players are in, out of the places when the store shows them; red once full."""
    if read.capacity is not None:
        text = t("badge.players_of", count=read.applicants, capacity=read.capacity)
    else:
        text = tn("badge.players", read.applicants)
    when = read.read_at
    tip = t("badge.players_tip", when=format_date(when.astimezone(), "day_month_time")) if when is not None else None
    return tk.badge(text, "removed" if read.full else None, tip)
