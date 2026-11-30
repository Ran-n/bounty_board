#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 14:30:45.295082
Revised: 2026/11/15 00:17:57.552223

Country picker, built into a text field like a standard phone input: a
flag and an arrow in front of the value open a menu of countries with a
search box. The menu opens on click, not on hover. The phone field shows the chosen country's dialling code before
the number; the Country field shows its name.

The menu's rows (one flag picture each, a few hundred in all) exist only
while it is open: built every time, a page with a couple of pickers per
player sent thousands of controls to the window and took seconds to show.
They go a moment after the menu shuts, not at once: Flutter reports the
close before the click that caused it, and a click on a row that has
already left the page is dropped, so the pick would be lost.
"""

import asyncio
from collections.abc import Callable

import flet as ft

from bounty_board.domain.phone_countries import PhoneCountry, phone_country, search_phone_countries
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.flags import flag

# Phone-input convention (intl-tel-input, MUI, Google): a 20 x 15 px (4:3) flag.
FLAG_WIDTH = 20
FLAG_HEIGHT = 15
MENU_WIDTH = 280
LIST_HEIGHT = 320
CLOSE_GRACE = 0.5
"""Seconds a shut menu keeps its rows, so the click that shut it still reaches its row."""


def flag_picture(code: str, width: float = FLAG_WIDTH) -> ft.Image | None:
    """The country's flag at ``width`` (4:3), or ``None`` when there is none; it is labelled with the country."""
    src = flag(code)
    if src is None:
        return None
    country = phone_country(code)
    return ft.Image(
        src=src,
        width=width,
        height=width * FLAG_HEIGHT / FLAG_WIDTH,
        fit=ft.BoxFit.CONTAIN,
        border_radius=2,
        semantics_label=t("picture.flag_of", name=country.name) if country else None,
    )


def flag_image(code: str) -> ft.Control:
    """The country's flag, or a globe when there is none (no country picked).

    Centred in a loose box: a field's icon slot is at least 48 x 48 and
    would otherwise stretch the flag to fill it.
    """
    mark = flag_picture(code) or ft.Icon(ft.Icons.PUBLIC, size=FLAG_WIDTH)
    return ft.Container(content=mark, alignment=ft.Alignment.CENTER, width=FLAG_WIDTH + 4)


class CountryPicker:
    """Flag-and-arrow button for a field's ``prefix_icon``.

    ``on_pick`` gets the chosen country; the menu closes by itself. Rows show
    the dialling code when ``dial_codes`` is set (phone fields).
    """

    def __init__(
        self, code: str, on_pick: Callable[[PhoneCountry], None], *, tooltip: str, dial_codes: bool = True
    ) -> None:
        self._on_pick = on_pick
        self._dial_codes = dial_codes
        self._rows: dict[str, ft.MenuItemButton] = {}
        self._opened = 0
        """Times the menu has opened; a pending drop of the rows is skipped once it opens again."""
        self._list = ft.ListView(height=LIST_HEIGHT, width=MENU_WIDTH)
        self._search = ft.TextField(
            hint_text=t("players.search_country"),
            prefix_icon=ft.Icons.SEARCH,
            dense=True,
            autofocus=True,
            text_size=13,
            on_change=lambda e: self._filter(e.control.value or ""),
        )
        self._button = ft.SubmenuButton(
            content=self._face(code),
            controls=[ft.Container(self._search, padding=8, width=MENU_WIDTH), self._list],
            tooltip=tooltip,
            style=ft.ButtonStyle(
                bgcolor=ft.Colors.TRANSPARENT,
                padding=ft.Padding.only(left=4, right=2),
                shape=ft.RoundedRectangleBorder(radius=4),
            ),
            on_open=lambda _: self._open(),
            on_close=self._close,
        )
        # A lone SubmenuButton opens on hover; as the top item of a menu bar it opens on click.
        bar = ft.MenuBar(
            controls=[self._button],
            style=ft.MenuStyle(
                bgcolor=ft.Colors.TRANSPARENT,
                shadow_color=ft.Colors.TRANSPARENT,
                elevation=0,
                padding=0,
            ),
        )
        self.control = ft.Container(bar, width=FLAG_WIDTH + 36)

    @staticmethod
    def _face(code: str) -> ft.Row:
        return ft.Row(
            [flag_image(code), ft.Icon(ft.Icons.ARROW_DROP_DOWN, size=18, color=tk.MUTED)], spacing=0, tight=True
        )

    def _row(self, country: PhoneCountry) -> ft.MenuItemButton:
        return ft.MenuItemButton(
            leading=flag_image(country.code),
            content=ft.Row(
                [
                    ft.Text(country.name, size=13, expand=True, no_wrap=True, overflow=ft.TextOverflow.ELLIPSIS),
                    *([ft.Text(country.dial_code, size=12, color=tk.MUTED)] if self._dial_codes else []),
                ],
                width=MENU_WIDTH - 80,
            ),
            close_on_click=True,
            on_click=lambda _: self._pick(country),
        )

    def _filter(self, query: str) -> None:
        self._list.controls = [self._country_row(c) for c in search_phone_countries(query)]
        self._list.update()

    def _country_row(self, country: PhoneCountry) -> ft.MenuItemButton:
        row = self._rows.get(country.code)
        if row is None:
            row = self._rows[country.code] = self._row(country)
        return row

    def _open(self) -> None:
        """Fill the menu with every country, search cleared."""
        self._opened += 1
        if self._search.value:
            self._search.value = ""
            self._search.update()
        self._filter("")

    async def _close(self, _: ft.Event[ft.SubmenuButton] | None) -> None:
        """Empty the menu, after ``CLOSE_GRACE``, so its rows aren't part of the page while it is shut."""
        opened = self._opened
        await asyncio.sleep(CLOSE_GRACE)
        if opened != self._opened:
            return
        self._list.controls = []
        self._rows.clear()
        self._list.update()

    def _pick(self, country: PhoneCountry) -> None:
        self._button.content = self._face(country.code)
        self._button.update()
        self._on_pick(country)


def dial_prefix(code: str) -> str | None:
    """Prefix for the phone field: the country's dialling code, or nothing."""
    country = phone_country(code)
    return f"{country.dial_code} " if country else None
