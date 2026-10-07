#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.811611
Revised: 2026/10/07 10:04:00.051759

A row of filter chips: "All" plus one chip per option.

The selection is either ``None`` (every option, including ones that appear
later, e.g. a new region) or an explicit set. Picking every option one by one
goes back to ``None``.
"""

from collections.abc import Callable

import flet as ft

from bounty_board.i18n import t

ALL = "*"
"""The chip that picks every option (shown as "All")."""


class ChipFilter:
    def __init__(
        self, saved: list[str] | None, on_change: Callable[[], None], label: Callable[[str], str] = str
    ) -> None:
        """``label`` names an option on its chip (options themselves are saved as given)."""
        self._label = label
        self._picked: set[str] | None = set(saved) if saved is not None else None
        self._options: list[str] = []
        self._on_change = on_change
        self.control = ft.Row(spacing=6, wrap=True)

    @property
    def selected(self) -> frozenset[str]:
        """Options currently shown."""
        return frozenset(self._options if self._picked is None else self._picked & set(self._options))

    @property
    def saved(self) -> list[str] | None:
        """What to remember: ``None`` for every option, otherwise the picked ones."""
        return sorted(self._picked) if self._picked is not None else None

    def set_options(self, options: list[str]) -> None:
        self._options = list(options)
        self.control.controls = [self._chip(ALL, self._picked is None)] + [
            self._chip(o, self._picked is None or o in self._picked) for o in self._options
        ]

    def toggle(self, label: str) -> None:
        if label == ALL:
            self._picked = set() if self._picked is None else None
        else:
            current = set(self._options) if self._picked is None else self._picked
            picked = current ^ {label}
            self._picked = None if picked >= set(self._options) else picked
        self.set_options(self._options)
        self._on_change()

    def _chip(self, label: str, selected: bool) -> ft.Chip:
        text = t("filter.all") if label == ALL else self._label(label)
        return ft.Chip(label=text, selected=selected, on_select=lambda _: self.toggle(label))
