#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.811611
Revised: 2026/10/09 12:59:38.345564

A row of filter chips: "All" plus one chip per option (selection rules in
``OptionFilter``).
"""

from collections.abc import Callable

import flet as ft

from bounty_board.i18n import t
from bounty_board.ui.views.option_filter import ALL, OptionFilter

__all__ = ["ALL", "ChipFilter"]


class ChipFilter(OptionFilter):
    def __init__(
        self, saved: list[str] | None, on_change: Callable[[], None], label: Callable[[str], str] = str
    ) -> None:
        super().__init__(saved, on_change, label)
        self.control = ft.Row(spacing=6, wrap=True)

    def _render(self) -> None:
        self.control.controls = [self._chip(o) for o in (ALL, *self._options)]

    def _chip(self, option: str) -> ft.Chip:
        text = t("filter.all") if option == ALL else self._label(option)
        return ft.Chip(label=text, selected=self.is_on(option), on_select=lambda _: self.toggle(option))
