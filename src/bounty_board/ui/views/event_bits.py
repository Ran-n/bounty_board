#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.375914
Revised: 2026/11/15 02:47:41.165718

Pieces of a tournament shared by the list card and the map panel: the price
badge, the prize table with its pictures, the
strip of saved players (mark who is going, copy details while registering)
and the read-only line of who is going. Also the card
frame, date block and change history every event card uses (tournaments and
store events).
"""

import datetime as dt
from collections.abc import Callable

import flet as ft

from bounty_board.domain.alerts import change_line
from bounty_board.domain.events import FieldChange
from bounty_board.domain.players import PLAYER_FIELDS, Player, player_field_label
from bounty_board.domain.pricing import TicketPrice
from bounty_board.domain.prizes import PrizeGallery, PrizeTable, pictures_for, unmatched
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import countdown, distance_label, listed, local_stamp, price_label, price_note
from bounty_board.ui.picture_stage import Enlarging, enlarged_view

THUMB_HEIGHT = 84


def price_badge(price: TicketPrice | None) -> ft.Container | None:
    label = price_label(price)
    if label is None:
        return None
    return tk.badge(t("badge.entry", price=label), tooltip=price_note(price))


def countdown_badge(days: int | None) -> ft.Container | None:
    """TODAY, TOMORROW or in Nd, neutral; ``None`` when the tournament is past or undated."""
    text = countdown(days)
    return tk.badge(text) if text else None


def distance_badge(km: float | None) -> ft.Container | None:
    """The distance from home; ``None`` when no home is set."""
    text = distance_label(km)
    return tk.badge(text, tooltip=t("badge.distance")) if text else None


def prizes_button(shown: bool, toggle: Callable[[], None]) -> ft.TextButton:
    """Opens (or hides) the tournament's prize table."""
    return ft.TextButton(
        t("card.hide_prizes") if shown else t("card.prizes"),
        icon=ft.Icons.EMOJI_EVENTS_OUTLINED,
        on_click=lambda _: toggle(),
    )


def event_page_button(url: str, open_url: Callable[[str], None]) -> ft.TextButton:
    """Opens the tournament's page on the official site (through ``open_url``, the app's own link handling)."""
    return ft.TextButton(t("card.event_page"), icon=ft.Icons.LINK, on_click=lambda _: open_url(url))


def prize_table(table: PrizeTable, gallery: PrizeGallery, pictures: Enlarging) -> ft.Container:
    """Champion first; each item with its pictures (click one to enlarge it in place), then any pictures left over."""
    if not table:
        body: list[ft.Control] = [ft.Text(t("prizes.none"), size=12)]
    else:
        body = [
            ft.Row(
                [
                    ft.Text(tier.label, size=12, weight=ft.FontWeight.W_600, width=96),
                    ft.Column(
                        [_prize_item(item, gallery, pictures) for item in tier.items],
                        spacing=4,
                        expand=True,
                        horizontal_alignment=ft.CrossAxisAlignment.STRETCH,
                    ),
                ],
                vertical_alignment=ft.CrossAxisAlignment.START,
            )
            for tier in reversed(table)
        ]
        extra = unmatched(table, gallery)
        if extra:
            body.append(ft.Text(t("prizes.more_pictures"), size=12, weight=ft.FontWeight.W_600))
            body += [
                ft.Column([ft.Text(p.caption, size=12), *_thumbnails(p.urls, p.caption, pictures)], spacing=2)
                for p in extra
            ]
    return ft.Container(
        content=ft.Column(body, spacing=6, horizontal_alignment=ft.CrossAxisAlignment.STRETCH),
        bgcolor=ft.Colors.SURFACE_CONTAINER_HIGHEST,
        border_radius=8,
        padding=10,
        margin=ft.Margin.only(top=4),
    )


def _prize_item(item: str, gallery: PrizeGallery, pictures: Enlarging) -> ft.Control:
    text = ft.Text(item, size=12, selectable=True)
    urls = pictures_for(item, gallery)
    if not urls:
        return text
    return ft.Column(
        [text, *_thumbnails(urls, item, pictures)],
        spacing=2,
        horizontal_alignment=ft.CrossAxisAlignment.STRETCH,
    )


def _thumbnails(urls: tuple[str, ...], caption: str, pictures: Enlarging) -> list[ft.Control]:
    """The item's pictures as thumbnails; when one of them is enlarged, that picture is shown big above them."""
    key = (caption, urls)
    label = t("picture.prize_of", name=caption)
    row = ft.Row(
        [
            tk.plain_button(
                ft.Image(
                    src=pictures.image(url),
                    height=THUMB_HEIGHT,
                    fit=ft.BoxFit.CONTAIN,
                    border_radius=4,
                    semantics_label=label,
                ),
                lambda _, i=i: pictures.zoom.open(key, urls, i),
                t("prizes.view_bigger"),
                radius=4,
            )
            for i, url in enumerate(urls)
        ],
        spacing=6,
        wrap=True,
    )
    shown = pictures.zoom.showing(key)
    if shown is None:
        return [row]
    enlarged_urls, index = shown
    big = enlarged_view(
        pictures.page,
        pictures.browsers,
        label,
        enlarged_urls,
        index,
        pictures.image,
        on_close=pictures.zoom.close,
        on_step=pictures.zoom.step,
    )
    return [big, row]


def player_strip(
    players: list[Player],
    going: frozenset[int],
    toggle_going: Callable[[int, bool], None],
    copy: Callable[[str, str], None],
    on_close: Callable[[], None],
) -> ft.Container:
    """Saved players: a chip to mark each one as going, and one click per field to copy into the registration form."""
    if not players:
        rows: list[ft.Control] = [ft.Text(t("players.strip.none"), size=12)]
    else:
        rows = [_player_row(p, p.id in going, toggle_going, copy) for p in players if p.id is not None]
    header = ft.Row([
        ft.Text(t("players.strip.title"), size=12, weight=ft.FontWeight.W_600, expand=True),
        ft.IconButton(ft.Icons.CLOSE, tooltip=t("common.close"), icon_size=18, on_click=lambda _: on_close()),
    ])
    return ft.Container(
        content=ft.Column([header, *rows], spacing=6),
        bgcolor=ft.Colors.SURFACE_CONTAINER_HIGHEST,
        border_radius=8,
        padding=10,
        margin=ft.Margin.only(top=4),
    )


def going_line(players: list[Player], going: frozenset[int]) -> ft.Row | None:
    """Who is going (by handle, in saved order), read-only; ``None`` when nobody is, so the card stays short."""
    handles = [p.handle for p in players if p.id in going]
    if not handles:
        return None
    return ft.Row(
        [
            ft.Icon(ft.Icons.CONFIRMATION_NUMBER_OUTLINED, size=16, color=tk.MUTED),
            ft.Text(t("going.label"), size=12),
            ft.Text(listed(handles), size=12, weight=ft.FontWeight.W_600, expand=True),
        ],
        spacing=4,
    )


def going_button(players_open: bool, toggle: Callable[[], None]) -> ft.TextButton:
    """Opens (or hides) the players strip, where who is going gets marked."""
    return ft.TextButton(
        t("card.hide_going") if players_open else t("card.going"),
        icon=ft.Icons.CONFIRMATION_NUMBER_OUTLINED,
        tooltip=t("card.going_tip"),
        on_click=lambda _: toggle(),
    )


def _player_row(
    player: Player, going: bool, toggle_going: Callable[[int, bool], None], copy: Callable[[str, str], None]
) -> ft.Control:
    chips: list[ft.Control] = []
    if player.full_name:
        chips.append(_copy_chip(t("players.full_name"), player.full_name, copy))
    if player.phone_country_code and player.phone:
        chips.append(_copy_chip(t("players.full_phone"), player.full_phone, copy))
    chips += [
        _copy_chip(player_field_label(name), getattr(player, name), copy)
        for name in PLAYER_FIELDS
        if getattr(player, name)
    ]
    going_chip = ft.Chip(
        label=ft.Text(t("going.chip"), size=12),
        leading=ft.Icon(ft.Icons.CONFIRMATION_NUMBER_OUTLINED, size=14),
        selected=going,
        show_checkmark=False,
        tooltip=t("going.unmark" if going else "going.mark", name=player.handle),
        on_select=lambda _, pid=player.stored_id: toggle_going(pid, not going),
    )
    name = ft.Text(player.display_name, size=13, weight=ft.FontWeight.W_600)
    return ft.Column(
        [
            ft.Row([name, going_chip], spacing=8, vertical_alignment=ft.CrossAxisAlignment.CENTER),
            ft.Row(chips, spacing=6, wrap=True),
        ],
        spacing=2,
    )


def _copy_chip(label: str, value: str, copy: Callable[[str, str], None]) -> ft.Chip:
    return ft.Chip(
        label=ft.Text(t("common.labelled", label=label, value=value), size=12),
        leading=ft.Icon(ft.Icons.CONTENT_COPY, size=14),
        tooltip=t("common.copy_what", what=label, what_lower=label.lower()),
        on_click=lambda _: copy(value, label),
    )


def event_card(date: ft.Control, body: ft.Control, faded: bool) -> ft.Container:
    """The frame of one event in a list: date block on the left, details on the right."""
    return ft.Container(
        content=ft.Row([date, body], vertical_alignment=ft.CrossAxisAlignment.START, spacing=14),
        bgcolor=ft.Colors.SURFACE_CONTAINER_LOW,
        border=ft.Border.all(1, ft.Colors.OUTLINE_VARIANT),
        border_radius=12,
        padding=ft.Padding.symmetric(horizontal=14, vertical=12),
        opacity=0.5 if faded else 1.0,
    )


def date_block(day: str, below: str) -> ft.Container:
    """Big day number over a small line (month, or time of day)."""
    return ft.Container(
        content=ft.Column(
            [ft.Text(day, size=26, weight=ft.FontWeight.BOLD), ft.Text(below, size=12, color=tk.MUTED)],
            spacing=0,
            horizontal_alignment=ft.CrossAxisAlignment.CENTER,
        ),
        width=56,
        border=ft.Border.only(right=ft.BorderSide(1, ft.Colors.OUTLINE_VARIANT)),
    )


def history_panel(history: list[tuple[dt.datetime, FieldChange]]) -> ft.Container:
    rows: list[ft.Control] = [
        ft.Text(
            f"{local_stamp(at)}  {change_line(c)}",
            size=12,
            selectable=True,
        )
        for at, c in history
    ]
    return ft.Container(
        content=ft.Column(rows or [ft.Text(t("history.none"), size=12)], spacing=2),
        bgcolor=ft.Colors.SURFACE_CONTAINER_HIGHEST,
        border_radius=8,
        padding=10,
        margin=ft.Margin.only(top=4),
    )
