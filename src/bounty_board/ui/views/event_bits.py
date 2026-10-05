#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.375914
Revised: 2026/10/05 11:16:14.448787

Pieces of a tournament shared by the list card and the map panel: the price
badge, the inline price editor, the prize table with its pictures, and the
strip of saved players' details to copy while registering.
"""

from collections.abc import Callable

import flet as ft

from bounty_board.domain.players import PLAYER_FIELDS, Player
from bounty_board.domain.pricing import TicketPrice
from bounty_board.domain.prizes import PrizeGallery, PrizeTable, pictures_for, unmatched
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import price_label, price_note

THUMB_HEIGHT = 84

type PriceSaver = Callable[[str], str | None]
"""Saves typed price text; returns an error message, or ``None`` on success."""


def price_badge(price: TicketPrice | None) -> ft.Container | None:
    label = price_label(price)
    if label is None:
        return None
    return tk.badge(f"{label} entry", "info" if price.manual else None, price_note(price))


def price_editor(price: TicketPrice | None, save: PriceSaver, on_done: Callable[[], None]) -> ft.Container:
    """Inline editor: type a price and press Enter; Clear goes back to the ticket page's price."""
    field = ft.TextField(
        label="Entry price",
        value=price.money.label() if price and price.money and price.manual else "",
        hint_text="e.g. 38, €38, 45 USD",
        helper=price_note(price),
        dense=True,
        width=240,
        autofocus=True,
    )

    def commit(_=None) -> None:
        field.error = save(field.value or "")
        if field.error is None:
            on_done()
        else:
            field.update()

    def clear(_) -> None:
        field.value = ""
        commit()

    field.on_submit = commit
    return ft.Container(
        content=ft.Row(
            [
                field,
                ft.FilledTonalButton("Save", icon=ft.Icons.CHECK, on_click=commit),
                ft.TextButton("Clear", icon=ft.Icons.CLEAR, on_click=clear, disabled=not (price and price.manual)),
                ft.TextButton("Cancel", on_click=lambda _: on_done()),
            ],
            vertical_alignment=ft.CrossAxisAlignment.START,
            wrap=True,
        ),
        padding=ft.Padding.only(top=6),
    )


type PictureViewer = Callable[[str, str], None]
"""Shows one picture (URL first) big inside the app, under a caption (second)."""


def prize_table(table: PrizeTable, gallery: PrizeGallery, show_picture: PictureViewer) -> ft.Container:
    """Champion first; each item with its pictures (click one to view it big), then any pictures left over."""
    if not table:
        body: list[ft.Control] = [ft.Text("No prize list on the official page yet.", size=12)]
    else:
        body = [
            ft.Row(
                [
                    ft.Text(tier.label, size=12, weight=ft.FontWeight.W_600, width=96),
                    ft.Column(
                        [_prize_item(item, gallery, show_picture) for item in tier.items], spacing=4, expand=True
                    ),
                ],
                vertical_alignment=ft.CrossAxisAlignment.START,
            )
            for tier in reversed(table)
        ]
        extra = unmatched(table, gallery)
        if extra:
            body.append(ft.Text("More pictures", size=12, weight=ft.FontWeight.W_600))
            body += [
                ft.Column([ft.Text(p.caption, size=12), _thumbnails(p.urls, p.caption, show_picture)], spacing=2)
                for p in extra
            ]
    return ft.Container(
        content=ft.Column(body, spacing=6),
        bgcolor=ft.Colors.SURFACE_CONTAINER_HIGHEST,
        border_radius=8,
        padding=10,
        margin=ft.Margin.only(top=4),
    )


def _prize_item(item: str, gallery: PrizeGallery, show_picture: PictureViewer) -> ft.Control:
    text = ft.Text(item, size=12, selectable=True)
    urls = pictures_for(item, gallery)
    return ft.Column([text, _thumbnails(urls, item, show_picture)], spacing=2) if urls else text


def _thumbnails(urls: tuple[str, ...], caption: str, show_picture: PictureViewer) -> ft.Row:
    return ft.Row(
        [
            ft.Container(
                content=ft.Image(src=url, height=THUMB_HEIGHT, fit=ft.BoxFit.CONTAIN, border_radius=4),
                tooltip="View bigger",
                on_click=lambda _, url=url: show_picture(url, caption),
                ink=True,
                border_radius=4,
            )
            for url in urls
        ],
        spacing=6,
        wrap=True,
    )


def player_strip(players: list[Player], copy: Callable[[str, str], None], on_close: Callable[[], None]) -> ft.Container:
    """Saved players' details, one click per field to copy into the registration form."""
    if not players:
        rows: list[ft.Control] = [
            ft.Text("No saved players yet. Add them in the Players tab to copy their details here.", size=12)
        ]
    else:
        rows = [_player_row(p, copy) for p in players]
    header = ft.Row([
        ft.Text("Copy into the registration form", size=12, weight=ft.FontWeight.W_600, expand=True),
        ft.IconButton(ft.Icons.CLOSE, tooltip="Close", icon_size=18, on_click=lambda _: on_close()),
    ])
    return ft.Container(
        content=ft.Column([header, *rows], spacing=6),
        bgcolor=ft.Colors.SURFACE_CONTAINER_HIGHEST,
        border_radius=8,
        padding=10,
        margin=ft.Margin.only(top=4),
    )


def _player_row(player: Player, copy: Callable[[str, str], None]) -> ft.Control:
    chips: list[ft.Control] = []
    if player.full_name:
        chips.append(_copy_chip("Full name", player.full_name, copy))
    chips += [_copy_chip(label, getattr(player, name), copy) for name, label in PLAYER_FIELDS if getattr(player, name)]
    return ft.Column(
        [ft.Text(player.display_name, size=13, weight=ft.FontWeight.W_600), ft.Row(chips, spacing=6, wrap=True)],
        spacing=2,
    )


def _copy_chip(label: str, value: str, copy: Callable[[str, str], None]) -> ft.Chip:
    return ft.Chip(
        label=ft.Text(f"{label}: {value}", size=12),
        leading=ft.Icon(ft.Icons.CONTENT_COPY, size=14),
        tooltip=f"Copy {label.lower()}",
        on_click=lambda _: copy(value, label),
    )
