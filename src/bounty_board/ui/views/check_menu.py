#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 12:59:38.269315
Revised: 2026/10/09 12:59:38.269315

A filter as one compact dropdown: "Type: All ▾" opens a checklist with
"All" and one row per option, each with how many items it has. Rows don't
close the menu, so several can be ticked in one go. It stays one button
however many options turn up (selection rules in ``OptionFilter``).

The rows are kept and changed in place: replacing them while the menu is
open would drop a click that is still on its way.
"""

from collections.abc import Callable, Mapping

import flet as ft

from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.option_filter import ALL, OptionFilter

MENU_WIDTH = 280
MENU_MAX_HEIGHT = 420


class CheckMenu(OptionFilter):
    def __init__(
        self,
        saved: list[str] | None,
        on_change: Callable[[], None],
        label: Callable[[str], str] = str,
        *,
        title: str,
        tooltip: str | None = None,
    ) -> None:
        """``title`` names what is filtered on the button ("Type")."""
        super().__init__(saved, on_change, label)
        self._title = title
        self._counts: Mapping[str, int] = {}
        self._rows: dict[str, ft.MenuItemButton] = {}
        self._button = ft.SubmenuButton(
            tooltip=tooltip,
            menu_style=ft.MenuStyle(max_size=ft.Size(MENU_WIDTH, MENU_MAX_HEIGHT)),
            style=ft.ButtonStyle(
                padding=ft.Padding.symmetric(horizontal=10),
                shape=ft.RoundedRectangleBorder(radius=8),
                side=ft.BorderSide(1, ft.Colors.OUTLINE_VARIANT),
            ),
        )
        # A lone SubmenuButton opens on hover; as the top item of a menu bar it opens on click.
        self.control = ft.MenuBar(
            controls=[self._button],
            style=ft.MenuStyle(
                bgcolor=ft.Colors.TRANSPARENT, shadow_color=ft.Colors.TRANSPARENT, elevation=0, padding=0
            ),
        )
        self._render()

    def set_options(self, options: list[str], counts: Mapping[str, int] | None = None) -> None:
        """``counts``: how many items each option has, shown on its row."""
        self._counts = dict(counts or {})
        super().set_options(options)

    @property
    def summary(self) -> str:
        """What the button says is shown: All, None, the one option, or "2 of 5"."""
        shown = self.selected
        if self._everything_shown:
            return t("filter.all")
        if not shown:
            return t("filter.none")
        if len(shown) == 1:
            return self._label(next(iter(shown)))
        return t("filter.some", shown=len(shown), total=len(self._options))

    @property
    def _everything_shown(self) -> bool:
        return self._picked is None or len(self.selected) == len(self._options)

    def _render(self) -> None:
        self._button.content = ft.Row(
            [
                ft.Icon(ft.Icons.FILTER_LIST, size=18, color=tk.MUTED),
                ft.Text(t("filter.titled", title=self._title, value=self.summary), size=13),
                ft.Icon(ft.Icons.ARROW_DROP_DOWN, size=18, color=tk.MUTED),
            ],
            spacing=6,
            tight=True,
        )
        self._button.controls = [self._row(o) for o in (ALL, *self._options)]

    def _row(self, option: str) -> ft.MenuItemButton:
        row = self._rows.get(option)
        if row is None:
            row = self._rows[option] = ft.MenuItemButton(close_on_click=False, on_click=lambda _: self.toggle(option))
        row.leading = ft.Icon(self._check_icon(option), size=20, color=tk.color("accent"))
        row.content = ft.Row(
            [
                ft.Text(
                    t("filter.all") if option == ALL else self._label(option),
                    size=13,
                    expand=True,
                    no_wrap=True,
                    overflow=ft.TextOverflow.ELLIPSIS,
                ),
                *([ft.Text(str(self._counts[option]), size=12, color=tk.MUTED)] if option in self._counts else []),
            ],
            width=MENU_WIDTH - 80,
        )
        return row

    def _check_icon(self, option: str) -> ft.IconData:
        if option != ALL:
            return ft.Icons.CHECK_BOX if self.is_on(option) else ft.Icons.CHECK_BOX_OUTLINE_BLANK
        if self._everything_shown:
            return ft.Icons.CHECK_BOX
        return ft.Icons.INDETERMINATE_CHECK_BOX if self.selected else ft.Icons.CHECK_BOX_OUTLINE_BLANK
