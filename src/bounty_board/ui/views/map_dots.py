#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 00:18:24.582417
Revised: 2026/11/02 08:41:03.946778

Map pins: a round dot centred on the venue, filled with the pin's colour and
carrying a small glyph (a cup for tournaments, a shop for stores), and an
optional one-line label ("Porto · 10 OCT") to its right or left. The same pin
is used at every zoom; map_clusters decides which labels have room, and where.

The marker box is symmetric around the dot, so the default centre alignment
puts the dot on the venue; the empty half across from the label takes no taps.
"""

from collections.abc import Callable

import flet as ft
import flet_map as fm

from bounty_board.ui import themes
from bounty_board.ui.views.map_clusters import Side, text_width

DOT = 16
"""The dot's diameter, in pixels."""
SELECTED_SCALE = 1.3
"""The selected pin's dot is this much bigger, so it stands out."""
GLYPH_SIZE = 10
OUTLINE = 1.5
LABEL_SIZE = 11
"""Font size of the label."""
LABEL_HEIGHT = 18
LABEL_PAD = 6
"""Label padding on each side."""
LABEL_GAP = 4
"""Space between the dot and its label."""
_SHADOW = ft.BoxShadow(blur_radius=4, color=ft.Colors.with_opacity(0.4, ft.Colors.BLACK))


def dot_size(selected: bool) -> float:
    return DOT * SELECTED_SCALE if selected else DOT


def label_width(text: str) -> float:
    """Rough width of a label with its padding, for sizing the marker and checking for overlap."""
    return text_width(text, LABEL_SIZE, bold=True) + 2 * LABEL_PAD


def venue_pin(
    *,
    coordinates: tuple[float, float],
    fill: str,
    glyph: ft.IconData,
    selected: bool,
    label: str | None,
    tooltip: str,
    on_tap: Callable[[], None],
    label_side: Side = "right",
) -> fm.Marker:
    """A dot centred on ``coordinates``, with ``label`` on ``label_side`` of it when given."""
    palette = themes.active()
    side = dot_size(selected)
    reach = side / 2 + (LABEL_GAP + label_width(label) if label else 0)
    width, height = 2 * reach, max(side, LABEL_HEIGHT if label else 0)
    left = reach - side / 2
    layers: list[ft.Control] = [
        ft.Container(
            ft.Icon(glyph, size=GLYPH_SIZE * side / DOT, color=palette.on(fill)),
            left=left,
            top=(height - side) / 2,
            width=side,
            height=side,
            bgcolor=fill,
            border=ft.Border.all(OUTLINE, palette.bg),
            border_radius=side / 2,
            alignment=ft.Alignment.CENTER,
            shadow=_SHADOW,
        )
    ]
    if label:
        back = fill if selected else palette.bg
        layers.append(
            ft.Container(
                ft.Text(label, size=LABEL_SIZE, weight=ft.FontWeight.W_600, color=palette.on(back), no_wrap=True),
                left=reach + side / 2 + LABEL_GAP if label_side == "right" else 0,
                top=(height - LABEL_HEIGHT) / 2,
                width=label_width(label),
                height=LABEL_HEIGHT,
                bgcolor=ft.Colors.with_opacity(0.92, back),
                border=ft.Border.all(1, fill),
                border_radius=LABEL_HEIGHT / 2,
                alignment=ft.Alignment.CENTER,
                shadow=_SHADOW,
            )
        )
    return fm.Marker(
        content=ft.GestureDetector(
            content=ft.Stack(layers, width=width, height=height, clip_behavior=ft.ClipBehavior.NONE, tooltip=tooltip),
            on_tap=lambda _: on_tap(),
            mouse_cursor=ft.MouseCursor.CLICK,
        ),
        coordinates=fm.MapLatitudeLongitude(*coordinates),
        width=width,
        height=height,
    )
