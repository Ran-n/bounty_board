#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.298388
Revised: 2026/10/06 11:06:27.837522

One tournament in the list: date block, place, badges (type first),
actions, and panels that expand in place (players to copy while registering,
prizes, change history).
"""

import datetime as dt
from collections.abc import Callable
from dataclasses import dataclass

import flet as ft

from bounty_board.application.board import RegionalView
from bounty_board.domain.events import FieldChange
from bounty_board.domain.players import Player
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import countdown, distance_label, local_stamp
from bounty_board.ui.views.event_bits import (
    PictureSource,
    PictureViewer,
    date_block,
    event_card,
    history_panel,
    player_strip,
    price_badge,
    prize_table,
)


@dataclass(frozen=True, slots=True)
class CardContext:
    now: dt.datetime
    today: dt.date
    remind_days: int
    open_url: Callable[[str], None]
    add_to_calendar: Callable[[RegionalView], None]
    toggle_history: Callable[[int], None]
    history: list[tuple[dt.datetime, FieldChange]] | None
    """Change history when expanded, else ``None``."""
    show_on_map: Callable[[RegionalView], None]
    show_picture: PictureViewer
    picture_src: PictureSource
    toggle_prizes: Callable[[int], None]
    prizes_open: bool
    players: list[Player]
    show_players: Callable[[int, bool], None]
    """Open (True) or close the strip of players to copy into the registration form."""
    players_open: bool
    copy: Callable[[str, str], None]
    """Copy a value (first) and say what it was (second)."""


def regional_card(v: RegionalView, ctx: CardContext) -> ft.Container:
    r = v.regional
    removed, past = v.removed_at is not None, v.is_past(ctx.today)
    title_style = ft.TextStyle(decoration=ft.TextDecoration.LINE_THROUGH) if removed else None
    body = ft.Column(
        [
            ft.Text(v.city, size=16, weight=ft.FontWeight.W_600, style=title_style),
            ft.Text(f"{r.date_text} · {r.organizer} · {r.region}", size=13, color=tk.MUTED),
            ft.Text(r.venue, size=13, color=tk.MUTED, selectable=True),
            *([ft.Text(r.registration_note, size=12, italic=True, color=tk.MUTED)] if r.registration_note else []),
            ft.Row(_badges(v, ctx, removed), spacing=6, wrap=True),
            _actions(v, ctx, removed),
            *([player_strip(ctx.players, ctx.copy, lambda: ctx.show_players(v.id, False))] if ctx.players_open else []),
            *([prize_table(v.prizes, v.prize_pictures, ctx.show_picture, ctx.picture_src)] if ctx.prizes_open else []),
            *([history_panel(ctx.history)] if ctx.history is not None else []),
        ],
        spacing=3,
        expand=True,
    )
    return event_card(_date_block(v), body, faded=removed or past)


def _date_block(v: RegionalView) -> ft.Container:
    day = str(v.span.start.day) if v.span else "?"
    month = f"{v.span.start:%b}".upper() if v.span else ""
    return date_block(day, month)


def _badges(v: RegionalView, ctx: CardContext, removed: bool) -> list[ft.Control]:
    out: list[ft.Control] = [tk.badge(v.tournament.upper(), "accent", "Tournament type")]
    if removed:
        out.append(tk.badge("REMOVED", "removed", f"Gone from the site since {local_stamp(v.removed_at)}"))
    if v.is_new(ctx.now):
        out.append(tk.badge("NEW", "new", f"First seen {local_stamp(v.first_seen)}"))
    if v.is_changed(ctx.now):
        out.append(tk.badge("CHANGED", "changed", f"Changed {local_stamp(v.last_changed_at)}"))
    days = v.days_until(ctx.today)
    label = countdown(days)
    if v.is_ongoing(ctx.today):
        out.append(tk.badge("ON NOW", "soon"))
    elif label:
        out.append(tk.badge(label, "soon" if days <= ctx.remind_days else None))
    if v.registration_opens_at is not None:
        opens = v.registration_opens_at
        verb = "Registration opened" if opens <= ctx.now else "Registration opens"
        out.append(tk.badge(f"{verb} {opens.astimezone():%d %b %H:%M}", "info"))
    price = price_badge(v.price)
    if price is not None:
        out.append(price)
    distance = distance_label(v.distance_km)
    if distance:
        out.append(tk.badge(distance, tooltip="Distance from home"))
    return out


def _actions(v: RegionalView, ctx: CardContext, removed: bool) -> ft.Row:
    r = v.regional

    def register(_) -> None:
        ctx.open_url(r.link)
        ctx.show_players(v.id, True)

    register_button = ft.FilledTonalButton(
        "Register",
        icon=ft.Icons.OPEN_IN_NEW,
        disabled=removed,
        tooltip="Open the registration page and show your saved players to copy from",
        on_click=register,
    )
    small = [
        ft.TextButton("Map", icon=ft.Icons.MAP_OUTLINED, on_click=lambda _: ctx.show_on_map(v)),
        ft.TextButton(
            "Hide prizes" if ctx.prizes_open else "Prizes",
            icon=ft.Icons.EMOJI_EVENTS_OUTLINED,
            on_click=lambda _: ctx.toggle_prizes(v.id),
        ),
        ft.TextButton(
            "Add to calendar",
            icon=ft.Icons.EVENT_OUTLINED,
            disabled=v.span is None,
            on_click=lambda _: ctx.add_to_calendar(v),
        ),
        ft.TextButton("Event page", icon=ft.Icons.LINK, on_click=lambda _: ctx.open_url(r.page_url)),
    ]
    if v.last_changed_at is not None:
        label = "Hide history" if ctx.history is not None else "History"
        small.append(ft.TextButton(label, icon=ft.Icons.HISTORY, on_click=lambda _: ctx.toggle_history(v.id)))
    return ft.Row([register_button, *small], spacing=2, wrap=True)
