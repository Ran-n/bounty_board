#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 19:17:06.522555
Revised: 2026/11/21 19:17:24.081753

"Enter automatically" on a player's card in the Players tab: their
automatic entry rules, one line each, edited in place (no dialog).

A line is a place (a store, the favourite stores, or within the alert
radius), seven weekday chips (all ticked at first) and the event type
chips (none at first), with ✕ at the end to delete it. A line with no day
or no type ticked arms nothing and says so. "+ Add rule" adds a line. Every
change is saved at once on a worker (``bounty-board-rule-save``), the line
dimmed meanwhile; the card is built again from what was stored, and a
failed save puts the line back as stored, with the reason.
"""

import logging
from collections.abc import Callable
from dataclasses import replace

import flet as ft

from bounty_board.application.failures import unexpected_failure_text
from bounty_board.application.services import AppServices
from bounty_board.domain.auto_entry_rules import AutoEntryRule, RuleScope
from bounty_board.domain.store_event_kinds import ALL_STORE_EVENT_KINDS, OTHER_KIND
from bounty_board.i18n import label, t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui

logger = logging.getLogger("bounty_board.ui.views.auto_entry_rules")

SAVE_THREAD = "bounty-board-rule-save"
STORE_KEY = "store:"
"""Dropdown key of one store: this, then its TCG+ organizer ID."""
PLACE_WIDTH = 260


class RuleEditor:
    def __init__(self, page: ft.Page, services: AppServices, reread: Callable[[], None]) -> None:
        """``reread`` reads the players again (the view's refresh) once a change is stored."""
        self._page = page
        self._s = services
        self._reread = reread
        self._busy: set[int | None] = set()
        """Rule IDs being saved (``None``: one being added, per player as ``-player_id``)."""

    def key(self, rules: list[AutoEntryRule]) -> tuple:
        """Everything the section shows, for the card cache."""
        return (tuple(rules), frozenset(self._busy))

    def section(self, player_id: int, rules: list[AutoEntryRule], stores: dict[int, str], radius_km: int) -> ft.Control:
        adding = -player_id in self._busy
        lines: list[ft.Control] = [ft.Text(t("player.auto_rules"), size=13, weight=ft.FontWeight.W_600)]
        lines += [self._line(r, stores, radius_km) for r in rules]
        lines.append(
            ft.Row([
                ft.TextButton(
                    t("player.auto_add_rule"),
                    icon=ft.Icons.ADD,
                    disabled=adding,
                    on_click=lambda _: self._add(player_id),
                )
            ])
        )
        return ft.Column(lines, spacing=8, tight=True)

    def _line(self, rule: AutoEntryRule, stores: dict[int, str], radius_km: int) -> ft.Control:
        busy = rule.id in self._busy
        place = ft.Dropdown(
            value=_place_key(rule),
            options=_places(stores, radius_km),
            dense=True,
            width=PLACE_WIDTH,
            disabled=busy,
            on_select=lambda e: self._save(_with_place(rule, e.control.value)),
        )
        delete = ft.IconButton(
            ft.Icons.CLOSE,
            tooltip=t("player.auto_delete_rule"),
            disabled=busy,
            on_click=lambda _: self._delete(rule),
        )
        rows: list[ft.Control] = [
            ft.Row([place, delete], spacing=6, vertical_alignment=ft.CrossAxisAlignment.CENTER),
            ft.Row(self._days(rule, busy), spacing=4, wrap=True),
            ft.Row(self._kinds(rule, busy), spacing=4, wrap=True),
        ]
        if not rule.ready:
            rows.append(ft.Text(t("player.auto_pick"), size=12, color=tk.MUTED))
        return ft.Container(
            ft.Column(rows, spacing=6, tight=True),
            padding=ft.Padding.only(left=8),
            border=ft.Border.only(left=ft.BorderSide(2, ft.Colors.OUTLINE_VARIANT)),
            opacity=0.5 if busy else 1.0,
        )

    def _days(self, rule: AutoEntryRule, busy: bool) -> list[ft.Control]:
        names = t("date.weekdays_short").split(",")
        return [
            ft.Chip(
                label=names[day],
                selected=day in rule.weekdays,
                disabled=busy,
                on_select=lambda _, day=day: self._save(replace(rule, weekdays=rule.weekdays ^ {day})),
            )
            for day in range(7)
        ]

    def _kinds(self, rule: AutoEntryRule, busy: bool) -> list[ft.Control]:
        return [
            ft.Chip(
                label=label("store_kind", kind),
                selected=kind in rule.kinds,
                disabled=busy,
                tooltip=t("player.auto_other_tip") if kind == OTHER_KIND else None,
                on_select=lambda _, kind=kind: self._save(replace(rule, kinds=rule.kinds ^ {kind})),
            )
            for kind in ALL_STORE_EVENT_KINDS
        ]

    # ------------------------------------------------------------- writes

    def _add(self, player_id: int) -> None:
        self._write(-player_id, lambda: self._s.auto_entry_rules.add(player_id), f"adding a rule for {player_id}")

    def _save(self, rule: AutoEntryRule) -> None:
        self._write(rule.id, lambda: self._s.auto_entry_rules.save(rule), f"saving rule {rule.id}")

    def _delete(self, rule: AutoEntryRule) -> None:
        rule_id = rule.id
        if rule_id is None:
            return
        self._write(rule_id, lambda: self._s.auto_entry_rules.delete(rule_id), f"deleting rule {rule_id}")

    def _write(self, busy_key: int | None, work: Callable[[], object], what: str) -> None:
        """Store a change on a worker, the line dimmed meanwhile; then read the players again."""
        self._busy.add(busy_key)
        self._reread()

        def done(_result: object, error: Exception | None) -> None:
            self._busy.discard(busy_key)
            if error is not None:
                tk.show_message(self._page, unexpected_failure_text(error), error=True)
            self._reread()

        run_off_ui(self._page, SAVE_THREAD, work, done, label=what)


def _places(stores: dict[int, str], radius_km: int) -> list[ft.DropdownOption]:
    """Favourite stores and the alert radius first, then every store the app knows, A-Z."""
    named = sorted(stores.items(), key=lambda item: item[1].casefold())
    return [
        ft.DropdownOption(key=RuleScope.FAVOURITES, text=t("player.auto_favourites")),
        ft.DropdownOption(key=RuleScope.RADIUS, text=t("player.auto_radius", km=radius_km)),
        *(ft.DropdownOption(key=f"{STORE_KEY}{store_id}", text=name) for store_id, name in named),
    ]


def _place_key(rule: AutoEntryRule) -> str:
    return f"{STORE_KEY}{rule.store_id}" if rule.scope is RuleScope.STORE else str(rule.scope)


def _with_place(rule: AutoEntryRule, key: str | None) -> AutoEntryRule:
    """The rule with the place picked in its dropdown."""
    if key and key.startswith(STORE_KEY):
        return replace(rule, scope=RuleScope.STORE, store_id=int(key.removeprefix(STORE_KEY)))
    return replace(rule, scope=RuleScope(key or RuleScope.FAVOURITES), store_id=None)
