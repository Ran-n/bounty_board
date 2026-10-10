#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 12:59:38.195598
Revised: 2026/10/09 12:59:38.195598

A filter over a changing set of options: "All" plus one toggle per option.

The selection is either ``None`` (every option, including ones that appear
later, e.g. a new region) or an explicit set. Picking every option one by one
goes back to ``None``. Subclasses only draw it (``ChipFilter``: a row of
chips; ``CheckMenu``: a dropdown checklist).
"""

from abc import ABC, abstractmethod
from collections.abc import Callable

ALL = "*"
"""The toggle that picks every option (shown as "All")."""


class OptionFilter(ABC):
    def __init__(
        self, saved: list[str] | None, on_change: Callable[[], None], label: Callable[[str], str] = str
    ) -> None:
        """``label`` names an option on screen (options themselves are saved as given)."""
        self._label = label
        self._picked: set[str] | None = set(saved) if saved is not None else None
        self._options: list[str] = []
        self._on_change = on_change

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
        self._render()

    def toggle(self, option: str) -> None:
        if option == ALL:
            self._picked = set() if self._picked is None else None
        else:
            current = set(self._options) if self._picked is None else self._picked
            picked = current ^ {option}
            self._picked = None if picked >= set(self._options) else picked
        self._render()
        self._on_change()

    def is_on(self, option: str) -> bool:
        """Whether the toggle for ``option`` (or ``ALL``) shows as picked."""
        return self._picked is None or (option != ALL and option in self._picked)

    @abstractmethod
    def _render(self) -> None:
        """Redraw the toggles for the current options and selection."""
