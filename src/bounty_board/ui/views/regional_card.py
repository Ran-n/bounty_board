#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.298388
Revised: 2026/10/08 14:00:59.088519

One tournament in the list: date block, place, badges (type first),
who of the saved players is going (read-only), actions, and panels that expand in place (players: mark who's
going and copy details while registering; prizes; change history).
"""

import datetime as dt
from collections.abc import Callable
from dataclasses import dataclass

import flet as ft

from bounty_board.application.board import RegionalView
from bounty_board.domain.events import FieldChange
from bounty_board.domain.players import Player
from bounty_board.i18n import format_date, label, t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import countdown, distance_label, local_stamp
from bounty_board.ui.views.event_bits import (
    PictureSource,
    PictureViewer,
    date_block,
    event_card,
    going_button,
    going_line,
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
    """Every saved player (for the going line, and the strip when open)."""
    toggle_going: Callable[[int, int, bool], None]
    """Mark (True) or unmark a player (second) as going to a tournament (first)."""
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
            ft.Text(f"{r.date_text} · {r.organizer} · {label('region', r.region)}", size=13, color=tk.MUTED),
            ft.Text(r.venue, size=13, color=tk.MUTED, selectable=True),
            *([ft.Text(r.registration_note, size=12, italic=True, color=tk.MUTED)] if r.registration_note else []),
            ft.Row(_badges(v, ctx, removed), spacing=6, wrap=True),
            *[x for x in (going_line(ctx.players, v.going),) if x is not None],
            _actions(v, ctx, removed),
            *([_players(v, ctx)] if ctx.players_open else []),
            *([prize_table(v.prizes, v.prize_pictures, ctx.show_picture, ctx.picture_src)] if ctx.prizes_open else []),
            *([history_panel(ctx.history)] if ctx.history is not None else []),
        ],
        spacing=3,
        expand=True,
    )
    return event_card(_date_block(v), body, faded=removed or past)


def _players(v: RegionalView, ctx: CardContext) -> ft.Container:
    return player_strip(
        ctx.players,
        v.going,
        lambda pid, on: ctx.toggle_going(v.id, pid, on),
        ctx.copy,
        lambda: ctx.show_players(v.id, False),
    )


def _date_block(v: RegionalView) -> ft.Container:
    day = str(v.span.start.day) if v.span else "?"
    month = format_date(v.span.start, "month").upper() if v.span else ""
    return date_block(day, month)


def _badges(v: RegionalView, ctx: CardContext, removed: bool) -> list[ft.Control]:
    out: list[ft.Control] = [tk.tag(v.tournament.upper(), t("badge.tournament_type"))]
    if removed:
        out.append(tk.badge(t("badge.removed"), "removed", t("badge.gone_from_site", when=local_stamp(v.removed_at))))
    if v.is_new(ctx.now):
        out.append(tk.badge(t("badge.new"), "new", t("badge.first_seen", when=local_stamp(v.first_seen))))
    if v.is_changed(ctx.now):
        out.append(tk.badge(t("badge.changed"), "changed", t("badge.changed_at", when=local_stamp(v.last_changed_at))))
    days = v.days_until(ctx.today)
    soon = countdown(days)
    if v.is_ongoing(ctx.today):
        out.append(tk.badge(t("badge.on_now"), "soon"))
    elif soon:
        out.append(tk.badge(soon, "soon" if days <= ctx.remind_days else None))
    if v.registration_opens_at is not None:
        opens = v.registration_opens_at
        when = format_date(opens.astimezone(), "day_month_time")
        key = "badge.registration_opened" if opens <= ctx.now else "badge.registration_opens"
        out.append(tk.badge(t(key, when=when), "info"))
    price = price_badge(v.price)
    if price is not None:
        out.append(price)
    distance = distance_label(v.distance_km)
    if distance:
        out.append(tk.badge(distance, tooltip=t("badge.distance")))
    return out


def _actions(v: RegionalView, ctx: CardContext, removed: bool) -> ft.Row:
    r = v.regional

    def register(_) -> None:
        ctx.open_url(r.link)
        ctx.show_players(v.id, True)

    register_button = ft.FilledTonalButton(
        t("card.register"),
        icon=ft.Icons.OPEN_IN_NEW,
        disabled=removed,
        tooltip=t("card.register_tip"),
        on_click=register,
    )
    small = [
        going_button(ctx.players_open, lambda: ctx.show_players(v.id, not ctx.players_open)),
        ft.TextButton(t("card.map"), icon=ft.Icons.MAP_OUTLINED, on_click=lambda _: ctx.show_on_map(v)),
        ft.TextButton(
            t("card.hide_prizes") if ctx.prizes_open else t("card.prizes"),
            icon=ft.Icons.EMOJI_EVENTS_OUTLINED,
            on_click=lambda _: ctx.toggle_prizes(v.id),
        ),
        ft.TextButton(
            t("card.add_to_calendar"),
            icon=ft.Icons.EVENT_OUTLINED,
            disabled=v.span is None,
            on_click=lambda _: ctx.add_to_calendar(v),
        ),
        ft.TextButton(t("card.event_page"), icon=ft.Icons.LINK, on_click=lambda _: ctx.open_url(r.page_url)),
    ]
    if v.last_changed_at is not None:
        text = t("card.hide_history") if ctx.history is not None else t("card.history")
        small.append(ft.TextButton(text, icon=ft.Icons.HISTORY, on_click=lambda _: ctx.toggle_history(v.id)))
    return ft.Row([register_button, *small], spacing=2, wrap=True)
