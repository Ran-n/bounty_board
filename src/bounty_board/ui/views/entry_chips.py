#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:24:53.123851
Revised: 2026/11/21 18:34:25.403091

How a player's chip in a store event's entry row looks.

Not entered reads as a button in the accent colour (an outline, "+ name");
entered is the theme's green status role (the NEW badge's), readable in
every theme. Before registration opens, the chip is an alarm instead: an
outline in the accent colour while not armed ("not yet"), filled with it
once armed, with the opening time ("⏰ name · Sat 10:00"). A running
request keeps the look, with a progress ring and "name…", and the chip is
disabled meanwhile.
"""

from collections.abc import Callable
from dataclasses import dataclass, replace

import flet as ft

from bounty_board.domain.players import Player
from bounty_board.i18n import t
from bounty_board.ui import themes

NO_BORDER = ft.BorderSide(0, ft.Colors.TRANSPARENT, style=ft.BorderStyle.NONE)


@dataclass(frozen=True)
class ChipLook:
    leading: ft.Control
    text: str
    colour: str | None
    bgcolor: str | None
    border: ft.BorderSide


def entry_look(player: Player, entered: bool, busy: bool) -> ChipLook:
    """A chip that enters the player now, or withdraws them when entered."""
    if entered:
        palette = themes.active()
        ink = palette.ink("new")
        look = ChipLook(
            ft.Icon(ft.Icons.CHECK_CIRCLE, size=16, color=ink),
            t("entry.registered_chip", name=player.handle),
            ink,
            palette.tint("new"),
            NO_BORDER,
        )
    else:
        icon = ft.Icon(ft.Icons.PERSON_ADD_ALT_1, size=16, color=ft.Colors.PRIMARY)
        look = ChipLook(icon, player.handle, None, None, ft.BorderSide(1, ft.Colors.PRIMARY))
    return _busy(look, player) if busy else look


def arm_look(player: Player, armed: bool, busy: bool, when: str) -> ChipLook:
    """A chip that arms the player to be entered at the opening (``when``, local), or disarms them."""
    if armed:
        palette = themes.active()
        fill = palette.role("accent")
        ink = palette.on(fill)
        look = ChipLook(
            ft.Icon(ft.Icons.ALARM_ON, size=16, color=ink),
            t("entry.armed_chip", name=player.handle, when=when),
            ink,
            fill,
            NO_BORDER,
        )
    else:
        icon = ft.Icon(ft.Icons.ALARM, size=16, color=ft.Colors.PRIMARY)
        look = ChipLook(icon, player.handle, None, None, ft.BorderSide(1, ft.Colors.PRIMARY))
    return _busy(look, player) if busy else look


def chip(look: ChipLook, selected: bool, busy: bool, tooltip: str, on_select: Callable[[object], None]) -> ft.Chip:
    return ft.Chip(
        label=ft.Text(look.text, size=13, weight=ft.FontWeight.W_600, color=look.colour),
        leading=look.leading,
        bgcolor=look.bgcolor,
        selected_color=look.bgcolor,
        border_side=look.border,
        selected=selected,
        show_checkmark=False,
        disabled=busy,
        tooltip=tooltip,
        on_select=on_select,
    )


def _busy(look: ChipLook, player: Player) -> ChipLook:
    return replace(
        look, leading=ft.ProgressRing(width=12, height=12, stroke_width=2), text=t("entry.working", name=player.handle)
    )
