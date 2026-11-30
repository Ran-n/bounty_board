#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:24:51.883875
Revised: 2026/11/21 18:34:25.267772

What a TCG+ entry came to, in words: shared by the message shown after a
click on a player's chip and the automatic entry's alert, so both say it the
same way.
"""

from bounty_board.application.failures import Source, failure_text
from bounty_board.application.ports.store_entries import SignedOutError
from bounty_board.domain.store_entries import EntryOutcome, EntryResult
from bounty_board.domain.store_events import StoreEvent
from bounty_board.i18n import format_date, t


def outcome_text(result: EntryResult, handle: str, e: StoreEvent) -> str:
    """The outcome of entering (or withdrawing) ``handle`` for the event, as one sentence."""
    named = result.outcome is EntryOutcome.TIME_CLASH and result.detail
    return t(
        f"entry.outcome.{result.outcome}{'_named' if named else ''}",
        name=handle,
        store=e.store_name,
        when=format_date(e.starts_at, "weekday_day_month_time"),
        detail=result.detail,
    )


def problem_text(error: BaseException, handle: str) -> str:
    """A TCG+ request that failed, in words: signed out names the player, anything else is TCG+'s failure."""
    if isinstance(error, SignedOutError):
        return t("entry.signed_out", name=handle)
    return failure_text(error, Source.TCG_PLUS)
