#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 19:17:06.793869
Revised: 2026/11/21 19:17:24.228742

"Enter *name* here every Monday": in an open store event's details, one
button per player signed in to TCG+. A click adds an automatic entry rule
for that store with the event's weekday (in the store's own time zone) and
type ticked, or ticks them on the player's rule for that store; the message
says where to find it. The habit is set up in one click per day.
"""

import logging
from collections.abc import Callable

import flet as ft

from bounty_board.application.board import StoreEventView
from bounty_board.application.failures import unexpected_failure_text
from bounty_board.application.services import AppServices
from bounty_board.domain.players import Player
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui

logger = logging.getLogger("bounty_board.ui.views.entry_habits")

THREAD = "bounty-board-rule-save"


class HabitButtons:
    def __init__(self, page: ft.Page, services: AppServices, rerender: Callable[[], None]) -> None:
        self._page = page
        self._s = services
        self._rerender = rerender
        self._busy: set[tuple[int, int]] = set()
        """(event, player) whose rule is being saved: its button is dimmed meanwhile."""

    def key(self, event_id: int) -> frozenset[int]:
        """The players whose button on this event is busy, for the card cache."""
        return frozenset(p for e, p in self._busy if e == event_id)

    def buttons(self, v: StoreEventView, players: list[Player]) -> list[ft.Control]:
        """One button per signed-in player; nothing for an event that can't be entered any more."""
        e = v.event
        if v.removed_at is not None or e.cancelled or not players:
            return []
        day = t("date.weekdays").split(",")[e.starts_at.weekday()]
        return [
            ft.Row(
                [
                    ft.TextButton(
                        t("store.enter_every", name=p.handle, day=day),
                        icon=ft.Icons.EVENT_REPEAT,
                        disabled=(e.id, p.stored_id) in self._busy,
                        on_click=lambda _, p=p: self._add(v, p),
                    )
                    for p in players
                ],
                spacing=6,
                wrap=True,
            )
        ]

    def _add(self, v: StoreEventView, player: Player) -> None:
        slot = (v.event.id, player.stored_id)
        self._busy.add(slot)
        self._rerender()

        def done(_rule: object, error: Exception | None) -> None:
            self._busy.discard(slot)
            if error is None:
                tk.show_message(self._page, t("store.rule_added", name=player.handle))
            else:
                tk.show_message(self._page, unexpected_failure_text(error), error=True)
            self._rerender()

        run_off_ui(
            self._page,
            THREAD,
            lambda: self._s.auto_entry_rules.add_habit(player.stored_id, v.event),
            done,
            label=f"weekly rule for player {player.stored_id} at store {v.event.store_id}",
        )
