#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 12:51:06.553130
Revised: 2026/11/02 08:41:05.005521

Stores tab radius: a slider over ``RADIUS_STEPS_KM`` (plus the radius in
settings, when it is none of them), the km it is on, and a button back to
the radius in settings. Dragging calls ``on_move`` at each step, so the list
follows live; letting go saves the pick (``StoreFilters.radius_km``, ``None``
when it is the one in settings) and calls ``on_pick``.
"""

from collections.abc import Callable

import flet as ft

from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.domain.preferences import MAX_STORE_RADIUS_KM, Settings
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk

RADIUS_STEPS_KM = (5, 10, 15, 25, 35, 50, 75, 100, 150, 200, 300, 400, MAX_STORE_RADIUS_KM)
SLIDER_WIDTH = 200
LABEL_WIDTH = 124
"""Fits the longest label, "A menos de 500 km" (es, gl: 114 px), so it never wraps or shifts the slider."""


def radius_steps(*also: int) -> list[int]:
    """The slider's stops: ``RADIUS_STEPS_KM`` and ``also`` (radii typed in settings), smallest first."""
    return sorted({*RADIUS_STEPS_KM, *also})


class RadiusFilter:
    def __init__(
        self, page: ft.Page, settings: SettingsRepository, on_move: Callable[[], None], on_pick: Callable[[], None]
    ) -> None:
        self._page = page
        self._settings = settings
        self._on_move = on_move
        self._on_pick = on_pick
        self._steps: list[int] = []
        self._label = ft.Text(size=13, width=LABEL_WIDTH, no_wrap=True)
        self._slider = ft.Slider(
            min=0, width=SLIDER_WIDTH, on_change=lambda _: self._moved(), on_change_end=lambda _: self._picked()
        )
        self._reset = ft.IconButton(ft.Icons.RESTART_ALT, icon_size=18, on_click=lambda _: self.reset())
        self.control = ft.Row(
            [ft.Icon(ft.Icons.NEAR_ME_OUTLINED, size=18, color=tk.MUTED), self._label, self._slider, self._reset],
            spacing=2,
            vertical_alignment=ft.CrossAxisAlignment.CENTER,
        )
        self.sync()

    @property
    def km(self) -> int:
        """The radius the slider is on (while dragging too)."""
        return self._steps[round(self._slider.value or 0)]

    def sync(self) -> None:
        """Show the saved radius, after a change elsewhere (a new radius in settings)."""
        current = self._settings.current
        self._steps = radius_steps(current.stores.radius_km, current.store_radius_km)
        self._slider.max = len(self._steps) - 1
        self._slider.divisions = len(self._steps) - 1
        self._slider.value = self._steps.index(current.store_radius_km)
        self._show()

    def reset(self) -> None:
        """Back to the radius in settings."""
        self._save(None)
        self.sync()
        self._on_move()
        self._on_pick()

    def _moved(self) -> None:
        self._show()
        self._on_move()

    def _picked(self) -> None:
        km = self.km
        self._save(None if km == self._settings.current.stores.radius_km else km)
        self._show()
        self._on_pick()

    def _save(self, km: int | None) -> None:
        def change(s: Settings) -> None:
            s.view.stores.radius_km = km

        tk.save_settings(self._page, self._settings, change)

    def _show(self) -> None:
        default = self._settings.current.stores.radius_km
        self._label.value = t("stores.radius", km=self.km)
        self._slider.label = t("unit.km", value=self.km)
        self._reset.disabled = self.km == default
        self._reset.tooltip = t("stores.radius_reset", km=default)
