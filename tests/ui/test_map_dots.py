#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 00:18:37.324719
Revised: 2026/10/10 00:18:37.324719

Compact map pins: tip on the venue, the count badge, the selected look and taps.
"""

from unittest.mock import MagicMock

import flet as ft
import flet_map as fm
import pytest

from bounty_board.ui import themes
from bounty_board.ui.views.map_dots import HEAD, SELECTED_SCALE, compact_pin, pin_size
from tests.ui.conftest import texts, walk

pytestmark = pytest.mark.ui


def pin(**overrides):
    values = {
        "coordinates": (41.15, -8.61),
        "fill": "#123456",
        "glyph": ft.Icons.EMOJI_EVENTS,
        "count": 1,
        "selected": False,
        "tooltip": "Porto · Regional · 10 OCT",
        "on_tap": MagicMock(),
    }
    return compact_pin(**{**values, **overrides})


def head(marker):
    return next(c for c in walk(marker.content) if isinstance(c, ft.Container) and c.rotate is not None)


def test_the_tip_sits_on_the_coordinate():
    marker = pin()
    assert marker.coordinates == fm.MapLatitudeLongitude(41.15, -8.61)
    assert marker.alignment == ft.Alignment.TOP_CENTER  # the box's bottom centre is on the point
    shape = head(marker)
    tip = shape.top + shape.height / 2 + shape.width / 2**0.5  # the turned square's sharp corner
    assert tip == pytest.approx(marker.height)
    assert shape.left + shape.width / 2 == pytest.approx(marker.width / 2)


def test_the_count_badge_shows_only_for_two_or_more():
    assert texts(pin(count=1).content) == []
    assert texts(pin(count=2).content) == ["2"]
    assert texts(pin(count=12).content) == ["12"]


def test_the_selected_pin_is_bigger():
    plain, chosen = head(pin()), head(pin(selected=True))
    assert plain.width == HEAD and chosen.width == pytest.approx(HEAD * SELECTED_SCALE)
    assert pin_size(True)[1] > pin_size(False)[1]


def test_the_fill_and_outline_follow_the_palette():
    palette = themes.active()
    shape = head(pin(fill=palette.fg))
    assert shape.bgcolor == palette.fg and shape.border.top.color == palette.bg


def test_the_tooltip_lists_the_venues():
    assert pin().content.content.tooltip == "Porto · Regional · 10 OCT"


def test_a_tap_calls_on_tap():
    tapped = MagicMock()
    pin(on_tap=tapped).content.on_tap(None)
    tapped.assert_called_once_with()
