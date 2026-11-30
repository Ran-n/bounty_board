#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 17:22:34.570579
Revised: 2026/11/15 00:18:05.078029

The panels a tournament can have open on the Tournaments tab's card and in the Map tab's side panel: its prize
table and the strip of saved players (who is going, and copying details while registering). Both views share the
handlers that open and close them and mark a player as going; which panels are open is kept by the owner, which
saves it with its settings. ``changed`` saves and redraws the owner after a panel opens or closes, ``reread``
reads the tournaments again after someone is marked as going.

Marking someone as going is a database write, so it runs on a worker: the chip shows the choice at once
(``going``), and nothing else is sent for that player until the write is done.
"""

from collections.abc import Callable

import flet as ft

from bounty_board.application.board import RegionalView
from bounty_board.application.services import AppServices
from bounty_board.domain.players import Player
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui, unexpected_text
from bounty_board.ui.views.event_bits import player_strip

GOING_THREAD = "bounty-board-going"


class TournamentPanels:
    def __init__(
        self,
        page: ft.Page,
        services: AppServices,
        prizes: set[int],
        players: set[int],
        changed: Callable[[], None],
        reread: Callable[[], None],
    ) -> None:
        self._page = page
        self._s = services
        self.prizes = prizes
        """Tournaments whose prize table is open (remembered by the owner)."""
        self.players = players
        """Tournaments whose strip of players is open (remembered by the owner)."""
        self._changed = changed
        self._reread = reread
        self._saving: dict[tuple[int, int], bool] = {}
        """The going choices being written, by (tournament, player): shown as made until the write is done."""

    def prizes_open(self, regional_id: int) -> bool:
        return regional_id in self.prizes

    def players_open(self, regional_id: int) -> bool:
        return regional_id in self.players

    def going(self, v: RegionalView) -> frozenset[int]:
        """Who is going to ``v``, with the choices still being written counted as made."""
        going = set(v.going)
        for (regional_id, player_id), on in self._saving.items():
            if regional_id != v.id:
                continue
            if on:
                going.add(player_id)
            else:
                going.discard(player_id)
        return frozenset(going)

    def toggle_prizes(self, regional_id: int) -> None:
        self.prizes ^= {regional_id}
        self._changed()

    def show_players(self, regional_id: int, show: bool) -> None:
        if show:
            self.players.add(regional_id)
        else:
            self.players.discard(regional_id)
        self._changed()

    def set_going(self, regional_id: int, player_id: int, going: bool) -> None:
        """Mark the player as going (or not) to the tournament; a choice already being written is left to finish."""
        key = (regional_id, player_id)
        if key in self._saving:
            return
        self._saving[key] = going
        self._changed()
        run_off_ui(
            self._page,
            GOING_THREAD,
            lambda: self._s.players.set_going(regional_id, player_id, going),
            lambda _, error: self._saved(key, error),
        )

    def _saved(self, key: tuple[int, int], error: Exception | None) -> None:
        """On the loop: the choice is in the database (or it is not, and the user is told), so read it again."""
        del self._saving[key]
        if error is not None:
            tk.show_message(self._page, unexpected_text(error), error=True)
        self._reread()


def players_strip(
    v: RegionalView, players: list[Player], panels: TournamentPanels, copy: Callable[[str, str], None]
) -> ft.Container:
    """The strip of saved players for ``v``: a chip to mark each one as going, and one click per field to copy."""
    return player_strip(
        players,
        panels.going(v),
        lambda pid, on: panels.set_going(v.id, pid, on),
        copy,
        lambda: panels.show_players(v.id, False),
    )
