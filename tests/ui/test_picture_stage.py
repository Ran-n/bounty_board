#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 18:04:58.170158
Revised: 2026/11/15 00:18:42.793886

Pictures that enlarge in place: the enlarged view's controls (close, open in browser, ‹ › and the counter) and the
state an owner keeps for the set enlarged."""

from types import SimpleNamespace
from unittest.mock import MagicMock

import flet as ft
import pytest

from bounty_board.ui.picture_stage import (
    ARROW_SIZE,
    ENLARGED_SHARE,
    FALLBACK_HEIGHT,
    FRAME_PADDING,
    EnlargedPicture,
    enlarged_height,
    enlarged_view,
    picture_arrow,
)
from tests.ui.conftest import texts, walk

LABEL = "Prize picture of Playmat"
URLS = ("https://x.test/a.png", "https://x.test/b.png", "https://x.test/c.png")


def _page(height: float | None = 900.0):
    return SimpleNamespace(window=SimpleNamespace(height=height), update=MagicMock())


def _browsers():
    return SimpleNamespace(open=MagicMock(return_value=True))


def _saved(url: str) -> str:
    return f"saved:{url}"


def _button(view, tooltip: str) -> ft.IconButton:
    return next(c for c in walk(view) if isinstance(c, ft.IconButton) and c.tooltip == tooltip)


def test_the_enlarged_height_is_most_of_the_window_and_a_fallback_while_unknown():
    assert enlarged_height(_page(900.0)) == 900.0 * ENLARGED_SHARE
    assert enlarged_height(_page(None)) == FALLBACK_HEIGHT * ENLARGED_SHARE


def test_a_single_enlarged_picture_shows_its_label_and_closes_by_button_or_click():
    closed = MagicMock()
    view = enlarged_view(_page(), _browsers(), LABEL, URLS[:1], 0, _saved, on_close=closed)
    frame = next(c for c in walk(view) if isinstance(c, ft.Container) and c.tooltip == "Show smaller")
    image = frame.content
    assert image.src == "saved:https://x.test/a.png" and image.semantics_label == LABEL
    assert not any(
        isinstance(c, ft.IconButton) and c.tooltip in ("Previous picture", "Next picture") for c in walk(view)
    )
    assert "1 / 1" not in texts(view)  # one picture: no counter
    frame.on_click(None)  # a click on the picture makes it small
    _button(view, "Close").on_click(None)
    assert closed.call_count == 2


@pytest.mark.regression
def test_the_enlarged_picture_is_as_tall_as_its_frame_so_a_small_source_grows():
    """An ``ft.Image`` with no size keeps its own, so a small picture stayed the same size inside the enlarged frame
    (seen in a screenshot). The image is given the frame's height, less its padding."""
    view = enlarged_view(_page(900.0), _browsers(), LABEL, URLS[:1], 0, _saved, on_close=MagicMock())
    image = next(c for c in walk(view) if isinstance(c, ft.Image))
    assert image.height == 900.0 * ENLARGED_SHARE - 2 * FRAME_PADDING


def test_open_in_browser_opens_the_original_address_in_the_chosen_browser():
    browsers = _browsers()
    view = enlarged_view(_page(), browsers, LABEL, URLS[:1], 0, _saved, on_close=MagicMock())
    next(c for c in walk(view) if isinstance(c, ft.TextButton) and c.content == "Open in browser").on_click(None)
    browsers.open.assert_called_once_with("https://x.test/a.png")


def test_several_pictures_go_round_with_arrows_and_say_which_one_of_how_many_is_shown():
    step = MagicMock()
    view = enlarged_view(_page(), _browsers(), LABEL, URLS, 1, _saved, on_close=MagicMock(), on_step=step)
    assert "2 / 3" in texts(view)
    _button(view, "Next picture").on_click(None)
    _button(view, "Previous picture").on_click(None)
    assert step.call_args_list == [((1,),), ((-1,),)]


def test_several_pictures_without_a_way_to_step_have_no_arrows():
    view = enlarged_view(_page(), _browsers(), LABEL, URLS, 0, _saved, on_close=MagicMock())
    assert not any(isinstance(c, ft.IconButton) and c.tooltip == "Next picture" for c in walk(view))
    assert "1 / 3" in texts(view)


def test_an_arrow_calls_its_handler_and_sits_at_its_place():
    handler = MagicMock()
    arrow = picture_arrow(True, handler, right=8, top=3)
    arrow.on_click(None)
    handler.assert_called_once_with()
    assert arrow.right == 8 and arrow.top == 3 and arrow.width == ARROW_SIZE


def test_an_owner_keeps_the_set_enlarged_and_redraws_when_it_changes():
    changed = MagicMock()
    zoom = EnlargedPicture(changed)
    assert zoom.showing("prize") is None
    zoom.open("prize", URLS, 1)
    assert zoom.showing("prize") == (URLS, 1) and zoom.showing("other") is None
    changed.assert_called_once_with()
    zoom.step(1)
    assert zoom.showing("prize") == (URLS, 2)
    zoom.step(1)
    assert zoom.showing("prize") == (URLS, 0)  # going round the set
    zoom.close()
    assert zoom.showing("prize") is None and changed.call_count == 4


@pytest.mark.parametrize("urls", [URLS[:1], ()])
def test_stepping_does_nothing_with_one_picture_or_when_none_is_enlarged(urls):
    changed = MagicMock()
    zoom = EnlargedPicture(changed)
    zoom.step(1)  # nothing enlarged
    if urls:
        zoom.open("prize", urls)
        changed.reset_mock()
        zoom.step(1)
    assert changed.call_count == 0
