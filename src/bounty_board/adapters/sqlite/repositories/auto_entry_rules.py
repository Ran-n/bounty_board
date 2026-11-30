#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 19:17:05.918051
Revised: 2026/11/21 19:17:05.918051

Each player's automatic entry rules, and the store events a player was
disarmed for by hand (which no rule arms again).
"""

from sqlalchemy import delete, select
from sqlalchemy.orm import Session

from bounty_board.adapters.sqlite.tables import (
    AutoEntryRuleDayRow,
    AutoEntryRuleKindRow,
    AutoEntryRuleRow,
    AutoEntrySkipRow,
)
from bounty_board.domain.auto_entry_rules import AutoEntryRule, RuleScope


class SqlAutoEntryRuleStore:
    def __init__(self, session: Session) -> None:
        self._s = session

    def all(self) -> list[AutoEntryRule]:
        """Every player's rules, each player's in their card's order."""
        days: dict[int, set[int]] = {}
        for d in self._s.scalars(select(AutoEntryRuleDayRow)):
            days.setdefault(d.rule_id, set()).add(d.weekday)
        kinds: dict[int, set[str]] = {}
        for k in self._s.scalars(select(AutoEntryRuleKindRow)):
            kinds.setdefault(k.rule_id, set()).add(k.kind)
        rows = self._s.scalars(
            select(AutoEntryRuleRow).order_by(
                AutoEntryRuleRow.player_id, AutoEntryRuleRow.position, AutoEntryRuleRow.id
            )
        )
        return [
            AutoEntryRule(
                player_id=r.player_id,
                scope=RuleScope(r.scope),
                store_id=r.store_id,
                weekdays=frozenset(days.get(r.id, ())),
                kinds=frozenset(kinds.get(r.id, ())),
                id=r.id,
                position=r.position,
            )
            for r in rows
        ]

    def save(self, rule: AutoEntryRule) -> AutoEntryRule:
        """Add the rule (no ``id``) or replace the stored one; returns it as stored."""
        row = AutoEntryRuleRow() if rule.id is None else self._s.get(AutoEntryRuleRow, rule.id)
        if row is None:
            raise KeyError(f"no automatic entry rule {rule.id}")
        row.player_id, row.scope, row.store_id, row.position = rule.player_id, rule.scope, rule.store_id, rule.position
        if rule.id is None:
            self._s.add(row)
        self._s.flush()
        self._s.execute(delete(AutoEntryRuleDayRow).where(AutoEntryRuleDayRow.rule_id == row.id))
        self._s.execute(delete(AutoEntryRuleKindRow).where(AutoEntryRuleKindRow.rule_id == row.id))
        self._s.add_all(AutoEntryRuleDayRow(rule_id=row.id, weekday=d) for d in sorted(rule.weekdays))
        self._s.add_all(AutoEntryRuleKindRow(rule_id=row.id, kind=k) for k in sorted(rule.kinds))
        self._s.flush()
        return AutoEntryRule(
            rule.player_id, rule.scope, rule.store_id, rule.weekdays, rule.kinds, id=row.id, position=rule.position
        )

    def delete(self, rule_id: int) -> None:
        self._s.execute(delete(AutoEntryRuleRow).where(AutoEntryRuleRow.id == rule_id))
        self._s.flush()

    def skip(self, player_id: int, event_id: int) -> None:
        if self._s.get(AutoEntrySkipRow, (player_id, event_id)) is None:
            self._s.add(AutoEntrySkipRow(player_id=player_id, store_event_id=event_id))
            self._s.flush()

    def skipped(self) -> set[tuple[int, int]]:
        """(player ID, store event ID) of every event a player was disarmed for by hand."""
        return {(r.player_id, r.store_event_id) for r in self._s.scalars(select(AutoEntrySkipRow))}
