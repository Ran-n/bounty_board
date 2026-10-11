#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:12.997886
Revised: 2026/10/10 15:35:12.997886

Filtering a tab by player: a dropdown with "everything", "anyone" and one
entry per player, shared by the Tournaments tab (who's going) and the Stores
tab (registered on TCG+). A saved pick whose player is gone falls back to
everything; with no players to pick, the dropdown is greyed out and says why.
"""

import flet as ft

from bounty_board.domain.players import Player
from bounty_board.domain.preferences import GOING_ANYONE


class PlayerFilter:
    def __init__(self, dropdown: ft.Dropdown, all_text: str, anyone_text: str, tip: str, needs_players: str) -> None:
        self._dropdown = dropdown
        self._all_text = all_text
        self._anyone_text = anyone_text
        self._tip = tip
        self._needs_players = needs_players
        self._players: list[Player] = []

    @property
    def value(self) -> str:
        """The pick as saved: ``""``, ``GOING_ANYONE`` or a player's ID."""
        return self._dropdown.value or ""

    def set_players(self, players: list[Player]) -> bool:
        """List these players (in this order); ``True`` when the saved pick was theirs no longer and fell back."""
        self._players = [p for p in players if p.id is not None]
        options = [
            ft.DropdownOption(key="", text=self._all_text),
            ft.DropdownOption(key=GOING_ANYONE, text=self._anyone_text),
        ] + [ft.DropdownOption(key=str(p.id), text=p.handle) for p in self._players]
        self._dropdown.options = options
        fell_back = self.value not in {o.key for o in options}
        if fell_back:
            self._dropdown.value = ""
        self._dropdown.disabled = not self._players
        self._dropdown.tooltip = self._tip if self._players else self._needs_players
        return fell_back

    def picked(self) -> frozenset[int] | None:
        """The players the filter keeps items for; ``None`` when it is off."""
        if self.value == GOING_ANYONE:
            return frozenset(p.id for p in self._players if p.id is not None)
        return frozenset({int(self.value)}) if self.value.isdigit() else None
