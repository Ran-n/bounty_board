#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 12:38:11.285239
Revised: 2026/10/06 12:38:11.285239

Reuse of built controls between renders.

Flet sends the window every control it hasn't seen before, so rebuilding a
list from scratch on each keystroke or background refresh re-sends all of
it, which makes the UI lag. A ``CardCache`` hands back the control built
for the same key in the previous render, so only cards whose key changed
are built and sent again. The key must hold everything the card shows (the
data, the open/closed panels, time-dependent flags, the theme).
"""

from collections.abc import Callable, Hashable

import flet as ft


class CardCache:
    def __init__(self) -> None:
        self._previous: dict[Hashable, ft.Control] = {}
        self._current: dict[Hashable, ft.Control] = {}

    def get(self, key: Hashable, build: Callable[[], ft.Control]) -> ft.Control:
        card = self._current.get(key) or self._previous.get(key)
        if card is None:
            card = build()
        self._current[key] = card
        return card

    def done(self) -> None:
        """End a render: cards not asked for in it are forgotten."""
        self._previous, self._current = self._current, {}
