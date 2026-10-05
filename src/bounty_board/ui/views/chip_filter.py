#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.811611
Revised: 2026/10/05 11:15:03.811611

A row of filter chips: "All" plus one chip per option.

The selection is either ``None`` (every option, including ones that appear
later, e.g. a new region) or an explicit set. Picking every option one by one
goes back to ``None``.
"""

from collections.abc import Callable

import flet as ft

ALL = "All"


class ChipFilter:
    def __init__(self, saved: list[str] | None, on_change: Callable[[], None]) -> None:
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
        return ft.Chip(label=label, selected=selected, on_select=lambda _: self.toggle(label))
