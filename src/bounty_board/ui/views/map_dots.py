#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 00:18:24.582417
Revised: 2026/10/10 00:18:37.551812

Compact map pins for the zoomed-out Map tab: a location marker per venue, its
tip on the venue, filled with the colour the full pin would use and carrying a
small glyph (a cup for tournaments, a shop for stores). Venues on the same spot
share one, with a round count badge on its head.

The marker is a rounded square with one sharp corner, turned 45° so the sharp
corner points down: a round head over a point, drawn with a real outline and
shadow (an icon glyph can't be outlined, and its tip sits above the glyph's box).
"""

import math
from collections.abc import Callable

import flet as ft
import flet_map as fm

from bounty_board.ui import themes

HEAD = 18
"""Side of the turned square, which is also the head's diameter, in pixels."""
SELECTED_SCALE = 1.25
"""The selected pin is this much bigger, so it stands out."""
GLYPH_SIZE = 10
BADGE_SIZE = 13
BADGE_ROOM = 5
"""Room around the head for the count badge to stick out on the top right."""
OUTLINE = 1.5
_SHADOW = ft.BoxShadow(blur_radius=4, color=ft.Colors.with_opacity(0.4, ft.Colors.BLACK))


def head_size(selected: bool) -> float:
    """The head's diameter (and the marker's width without the badge room)."""
    return HEAD * SELECTED_SCALE if selected else HEAD


def pin_size(selected: bool) -> tuple[float, float]:
    """Marker box (width, height): the head and its point, plus room for the badge above and beside it."""
    side = head_size(selected)
    return side + 2 * BADGE_ROOM, BADGE_ROOM + side / 2 + side / math.sqrt(2)


def compact_pin(
    *,
    coordinates: tuple[float, float],
    fill: str,
    glyph: ft.IconData,
    count: int,
    selected: bool,
    tooltip: str,
    on_tap: Callable[[], None],
) -> fm.Marker:
    """A location marker whose tip sits on ``coordinates``; a badge shows ``count`` when 2 or more."""
    palette = themes.active()
    side = head_size(selected)
    width, height = pin_size(selected)
    ink = palette.on(fill)
    shape = ft.Container(
        left=BADGE_ROOM,
        top=BADGE_ROOM,
        width=side,
        height=side,
        bgcolor=fill,
        border=ft.Border.all(OUTLINE, palette.bg),
        border_radius=ft.BorderRadius(top_left=side / 2, top_right=side / 2, bottom_left=side / 2, bottom_right=0),
        rotate=ft.Rotate(math.pi / 4, alignment=ft.Alignment.CENTER),
        shadow=_SHADOW,
    )
    icon = ft.Container(
        ft.Icon(glyph, size=GLYPH_SIZE * side / HEAD, color=ink),
        left=BADGE_ROOM,
        top=BADGE_ROOM,
        width=side,
        height=side,
        alignment=ft.Alignment.CENTER,
    )
    layers: list[ft.Control] = [shape, icon]
    if count >= 2:
        layers.append(
            ft.Container(
                ft.Text(str(count), size=8, weight=ft.FontWeight.BOLD, color=palette.fg),
                right=0,
                top=0,
                width=BADGE_SIZE,
                height=BADGE_SIZE,
                bgcolor=palette.bg,
                border=ft.Border.all(1, palette.fg),
                border_radius=BADGE_SIZE / 2,
                alignment=ft.Alignment.CENTER,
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
        alignment=ft.Alignment.TOP_CENTER,
    )
