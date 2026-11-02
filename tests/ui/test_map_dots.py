#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 00:18:37.324719
Revised: 2026/11/02 08:41:10.501862

Map pins: the dot on the venue, the label beside it, the selected look and taps.
"""

import datetime as dt
from pathlib import Path
from unittest.mock import MagicMock

import flet as ft
import flet_map as fm
import pytest

from bounty_board import i18n
from bounty_board.ui import themes
from bounty_board.ui.views.map_dots import (
    DOT,
    LABEL_GAP,
    LABEL_PAD,
    LABEL_SIZE,
    SELECTED_SCALE,
    label_width,
    venue_pin,
)
from tests.ui.conftest import YU_GOTHIC, needs_windows_fonts, texts, walk

pytestmark = pytest.mark.ui


def pin(**overrides):
    values = {
        "coordinates": (41.15, -8.61),
        "fill": "#123456",
        "glyph": ft.Icons.EMOJI_EVENTS,
        "selected": False,
        "label": "Porto · 10 OCT",
        "tooltip": "Porto · Regional · 10 OCT",
        "on_tap": MagicMock(),
    }
    return venue_pin(**{**values, **overrides})


def dot(marker):
    return next(c for c in walk(marker.content) if isinstance(c, ft.Container) and isinstance(c.content, ft.Icon))


def label(marker):
    return next(c for c in walk(marker.content) if isinstance(c, ft.Container) and isinstance(c.content, ft.Text))


def test_the_dot_sits_on_the_coordinate():
    marker = pin()
    assert marker.coordinates == fm.MapLatitudeLongitude(41.15, -8.61)
    assert marker.alignment is None  # the box is centred on the point
    shape = dot(marker)
    assert shape.left + shape.width / 2 == pytest.approx(marker.width / 2)
    assert shape.top + shape.height / 2 == pytest.approx(marker.height / 2)


def test_the_label_sits_right_of_the_dot_and_ends_at_the_box_edge():
    marker = pin()
    shape, text = dot(marker), label(marker)
    assert texts(marker.content) == ["Porto · 10 OCT"]
    assert text.left == pytest.approx(shape.left + shape.width + LABEL_GAP)
    assert text.left + text.width == pytest.approx(marker.width)
    assert text.width == label_width("Porto · 10 OCT")


def test_a_label_on_the_left_starts_at_the_box_edge_and_ends_before_the_dot():
    marker = pin(label_side="left")
    shape, text = dot(marker), label(marker)
    assert text.left == 0 and text.left + text.width + LABEL_GAP == pytest.approx(shape.left)
    assert shape.left + shape.width / 2 == pytest.approx(marker.width / 2)


def test_a_pin_without_a_label_is_just_the_dot():
    marker = pin(label=None)
    assert texts(marker.content) == [] and marker.width == DOT and marker.height == DOT


def test_the_selected_pin_is_bigger_and_its_label_takes_the_pin_colour():
    plain, chosen = pin(), pin(selected=True, fill="#abcdef")
    assert dot(plain).width == DOT and dot(chosen).width == pytest.approx(DOT * SELECTED_SCALE)
    assert "#abcdef" in label(chosen).bgcolor and themes.active().bg in label(plain).bgcolor


def test_the_fill_and_outline_follow_the_palette():
    palette = themes.active()
    shape = dot(pin(fill=palette.fg))
    assert shape.bgcolor == palette.fg and shape.border.top.color == palette.bg


def test_the_tooltip_lists_the_venues():
    assert pin().content.content.tooltip == "Porto · Regional · 10 OCT"


def test_a_tap_calls_on_tap():
    tapped = MagicMock()
    pin(on_tap=tapped).content.on_tap(None)
    tapped.assert_called_once_with()


SEGOE_UI_SEMIBOLD = Path("C:/Windows/Fonts/seguisb.ttf")
"""The label's weight (W_600) in Flutter's Windows font."""


@pytest.mark.regression
@needs_windows_fonts
@pytest.mark.parametrize("language", sorted(i18n.LANGUAGES))
def test_a_label_is_never_narrower_than_the_window_draws_it(language):
    """Widths were counted as if every character were Latin, so a Japanese day ("10月28日") was drawn wider than
    its fixed-width label and clipped."""
    from PIL import ImageFont

    i18n.choose(language)
    font = ImageFont.truetype(str(YU_GOTHIC if language == "ja" else SEGOE_UI_SEMIBOLD), LABEL_SIZE)
    for month in range(1, 13):
        day = i18n.format_date(dt.date(2026, month, 28), "day_month").upper()
        samples = [f"Porto · {day}", f"Mönchengladbach · {day} +12"] + ([f"東京 · {day}"] if language == "ja" else [])
        for text in samples:
            assert font.getlength(text) <= label_width(text) - 2 * LABEL_PAD, text
