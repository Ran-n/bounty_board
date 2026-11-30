#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 17:20:50.217206
Revised: 2026/11/15 02:47:40.157602

Pictures that enlarge in place, never in a dialog. A picture shown small (a prize's thumbnail, a product's big
picture, a store's banner) grows to the width of the card or panel it sits in and to most of the window's height,
with a close button, ‹ › and "n / total" when its set has several, and **Open in browser** for the original.
Clicking the enlarged picture closes it again.

``EnlargedPicture`` remembers which set an owner shows enlarged, since the owner's cards and panels are built again
on each redraw; its ``changed`` callback redraws the owner when that moves.
"""

from collections.abc import Callable, Hashable, Sequence
from dataclasses import dataclass

import flet as ft

from bounty_board.application.browsers import Browsers
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk

ARROW_SIZE = 40
"""Width and height of a ‹ or › button over a picture."""
ENLARGED_SHARE = 0.7
"""An enlarged picture's height as a share of the window's."""
FALLBACK_HEIGHT = 800
"""Window height assumed while Flet doesn't report one."""
FRAME_PADDING = 10
"""Space between an enlarged picture and its frame, on every side."""


def enlarged_height(page: ft.Page) -> float:
    """Most of the window's height, so the picture grows with the window and stays whole on screen."""
    return (page.window.height or FALLBACK_HEIGHT) * ENLARGED_SHARE


def picture_arrow(
    forward: bool,
    on_click: Callable[[], object],
    *,
    left: float | None = None,
    right: float | None = None,
    top: float | None = None,
) -> ft.IconButton:
    """‹ or › over a picture, on a see-through round of the surface colour so it shows on light and dark
    pictures alike; ``left`` or ``right`` and ``top`` position it in a ``Stack``."""
    return ft.IconButton(
        ft.Icons.CHEVRON_RIGHT if forward else ft.Icons.CHEVRON_LEFT,
        tooltip=t("common.next_picture" if forward else "common.previous_picture"),
        bgcolor=ft.Colors.with_opacity(0.7, ft.Colors.SURFACE),
        width=ARROW_SIZE,
        height=ARROW_SIZE,
        on_click=lambda _: on_click(),
        left=left,
        right=right,
        top=top,
    )


def enlarged_view(
    page: ft.Page,
    browsers: Browsers,
    label: str,
    urls: Sequence[str],
    index: int,
    src: Callable[[str], str],
    *,
    on_close: Callable[[], None],
    on_step: Callable[[int], object] | None = None,
) -> ft.Control:
    """``urls[index]`` enlarged in place, ``label`` saying what it is (for screen readers and its tooltip).

    ``src`` gives what to show for an address (its saved copy, or the address itself). With several pictures and
    ``on_step``, ‹ and › go round them and the header says which one of how many is shown.
    """
    height = enlarged_height(page)
    url, count = urls[index], len(urls)
    header: list[ft.Control] = [
        ft.Text(
            t("common.picture_of", n=index + 1, total=count) if count > 1 else "",
            size=12,
            color=tk.MUTED,
            expand=True,
        ),
        ft.TextButton(
            t("common.open_in_browser"),
            icon=ft.Icons.OPEN_IN_NEW,
            on_click=lambda _: tk.open_url(page, browsers, url),
        ),
        ft.IconButton(ft.Icons.CLOSE, tooltip=t("common.close"), on_click=lambda _: on_close()),
    ]
    picture = ft.Container(
        # Given the frame's height, so a small source grows to it (an unsized Image keeps its own size).
        content=ft.Image(
            src=src(url),
            fit=ft.BoxFit.CONTAIN,
            height=height - 2 * FRAME_PADDING,
            border_radius=8,
            semantics_label=label,
        ),
        alignment=ft.Alignment.CENTER,
        padding=FRAME_PADDING,
        bgcolor=ft.Colors.SURFACE_CONTAINER_HIGHEST,
        border_radius=10,
        height=height,
        tooltip=t("common.view_smaller"),
        on_click=lambda _: on_close(),
        ink=True,
    )
    frame: list[ft.Control] = [picture]
    if count > 1 and on_step is not None:
        top = (height - ARROW_SIZE) / 2
        frame += [
            picture_arrow(False, lambda: on_step(-1), left=8, top=top),
            picture_arrow(True, lambda: on_step(1), right=8, top=top),
        ]
    return ft.Column(
        [
            ft.Row(header, spacing=6, vertical_alignment=ft.CrossAxisAlignment.CENTER),
            ft.Stack(frame, height=height),
        ],
        spacing=6,
        horizontal_alignment=ft.CrossAxisAlignment.STRETCH,
    )


class EnlargedPicture:
    """The one picture set an owner shows enlarged in place, if any: ``key`` names the set (its owner's own
    choice), ``urls`` are its pictures and ``index`` the one enlarged. ``changed`` redraws the owner."""

    def __init__(self, changed: Callable[[], None]) -> None:
        self._changed = changed
        self._key: Hashable | None = None
        self._urls: tuple[str, ...] = ()
        self._index = 0

    def showing(self, key: Hashable) -> tuple[tuple[str, ...], int] | None:
        """The set's pictures and the one enlarged, when this is the set enlarged; ``None`` otherwise."""
        return (self._urls, self._index) if key == self._key else None

    def open(self, key: Hashable, urls: Sequence[str], index: int = 0) -> None:
        self._key, self._urls, self._index = key, tuple(urls), index
        self._changed()

    def close(self) -> None:
        self._key = None
        self._changed()

    def step(self, by: int) -> None:
        """Enlarge the picture ``by`` places on, going round the set; nothing with a single picture."""
        if self._key is None or len(self._urls) < 2:
            return
        self._index = (self._index + by) % len(self._urls)
        self._changed()


@dataclass(frozen=True, slots=True)
class Enlarging:
    """What a view needs to enlarge its pictures in place: the page, where "Open in browser" goes, what to show for
    each address (its saved copy, else the address) and the set enlarged now."""

    page: ft.Page
    browsers: Browsers
    image: Callable[[str], str]
    zoom: EnlargedPicture
