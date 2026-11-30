#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.225502
Revised: 2026/11/21 18:34:23.120185

Port: the user's own Bandai TCG+ account (sign-in, entering store events).

Signing in means handing over the account's session token (TCG+'s
``userToken``): read from a sign-in window (``SignInWindow``) once the user
has signed in there, or copied from the TCG+ site by hand. The app never sees
the Bandai Namco ID password. Every other call needs that token, and the same
window can show a TCG+ page signed in with it, for what TCG+ only takes from
its own site.
"""

import datetime as dt
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Protocol

from bounty_board.application.ports.site import SourceError
from bounty_board.domain.store_entries import Answer, EntryConditions, EntryResult, TcgPlusAccount


class SignedOutError(SourceError):
    """TCG+ no longer accepts the session token (expired, signed out elsewhere, or never valid)."""


class SignInWindowError(Exception):
    """The TCG+ window can't be shown: it would not start, or its browser engine failed."""


@dataclass(frozen=True, slots=True)
class Area:
    """A rectangle on the desktop, in screen pixels: where the app's window is, to open the sign-in window over."""

    left: int
    top: int
    width: int
    height: int


class SignInWindow(Protocol):
    def capture(self, over: Area | None = None) -> str | None:
        """Show the TCG+ site in a window of its own, centred ``over`` the app, and wait for the user to sign in.

        Returns the session token, or ``None`` when the window is closed first (by the user or ``close``).
        One window at a time. Raises ``SignInWindowError``.
        """
        ...

    def visit(self, token: str, url: str, over: Area | None = None) -> str | None:
        """Show ``url`` on the TCG+ site in that window, signed in with ``token``, until the user closes it.

        Returns the token the site holds by then (TCG+ may have renewed it), or ``None`` when ``close`` ended
        the window. Shares the one window with ``capture``. Raises ``SignInWindowError``.
        """
        ...

    def close(self) -> None:
        """Close the open window, if any, so ``capture`` or ``visit`` returns ``None``. Safe at any time."""
        ...


@dataclass(frozen=True, slots=True)
class Session:
    token: str
    account: TcgPlusAccount


class TcgPlusAccountApi(Protocol):
    def renew(self, token: str) -> str:
        """A fresh token for a still-valid session. Raises ``SignedOutError``."""
        ...

    def account(self, token: str) -> TcgPlusAccount:
        """Who the token belongs to. Raises ``SignedOutError``."""
        ...

    def conditions(self, token: str, event_id: int) -> EntryConditions:
        """What TCG+ says about entering the event, its questionnaire included. Raises ``SiteLayoutError``."""
        ...

    def register(self, token: str, event_id: int, answers: Sequence[Answer] = ()) -> EntryResult:
        """Enter the event, with the answers to its questionnaire (none when it asks nothing)."""
        ...

    def cancel(self, token: str, event_id: int) -> EntryResult: ...

    def entered(self, token: str) -> set[int]:
        """IDs of the upcoming events the user has entered."""
        ...

    def server_clock(self) -> tuple[dt.datetime, dt.datetime] | None:
        """TCG+'s time by its last answer on this thread (its ``Date`` header, whole seconds), and the PC's UTC time
        when that answer arrived; ``None`` before any answer, or when it had no readable ``Date``."""
        ...
