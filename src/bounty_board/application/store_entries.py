#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.309621
Revised: 2026/11/21 19:17:20.457388

Use case: enter store events on Bandai TCG+, each saved player with their
own TCG+ account.

Signing a player in means handing over the session token TCG+ keeps for the
account (its ``userToken``). Bandai Namco ID only ever sends players back to
its own registered pages, so the app can't receive the sign-in the usual way;
instead the user signs in to the TCG+ site in a sign-in window
(``SignInWindow``) and the token is read from there, or copies it over by
hand from a normal browser. The token is the account's own credential and
carries no password. It then lives in the OS credential store under that
player. When TCG+ stops accepting it, it is renewed once; if that fails too,
the player is signed out.

A token names the Bandai Namco ID it belongs to, so a token already used by
another saved player is refused (``AccountTakenError``) instead of being
kept twice.

Before registering, the event's entry conditions are read from TCG+ and
anything the app can't do (``domain.store_entries.entry_blocker``) is
answered without trying. Nothing is ever entered unless the user asks: by
clicking a player's chip, or by arming it ahead of time, which asks for the
entry the moment registration opens (``application.auto_entries``, through
``warm_up`` and ``fire``).
When the event asks a questionnaire, the first try (``enter``) hands the
questions back instead; ``register`` then sends the user's answers, after
reading the conditions again, so answers are never sent to a questionnaire
that changed meanwhile.

Which events each player has entered is read from TCG+ after signing in,
after each check (``refresh``), and kept up to date after every entry or
cancellation.

A cancellation TCG+ won't take from the app (``CANCEL_ON_SITE``) is done on
the event's TCG+ page, shown in the same window signed in as the player
(``cancel_on_site``); the entries are read again once it closes.

TCG+ takes one entry per time slot: refused because of another entry
starting within two hours (``TIME_CLASH``), the answer names that entry when
it is among the store events the app has.
"""

import datetime as dt
import json
import logging
import threading
from collections.abc import Callable, Sequence

from bounty_board.application.clock import Clock
from bounty_board.application.ports.settings import SecretVault, SecretVaultError, tcg_plus_account, tcg_plus_token
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.application.ports.store_entries import (
    Area,
    Session,
    SignedOutError,
    SignInWindow,
    TcgPlusAccountApi,
)
from bounty_board.domain.store_entries import (
    CLASH_WINDOW,
    Answer,
    EntryConditions,
    EntryOutcome,
    EntryResult,
    Questionnaire,
    TcgPlusAccount,
    answered,
    entry_blocker,
    missing_answers,
)
from bounty_board.i18n import format_date, t

logger = logging.getLogger("bounty_board.application.store_entries")


class AccountTakenError(Exception):
    """The TCG+ account is already signed in for another saved player."""

    def __init__(self, player_id: int) -> None:
        super().__init__(f"TCG+ account already used by player {player_id}")
        self.player_id = player_id


class StoreEntries:
    def __init__(
        self,
        api: TcgPlusAccountApi,
        window: SignInWindow,
        vault: SecretVault,
        uow: UnitOfWorkFactory,
        clock: Clock,
    ) -> None:
        self._api = api
        self._window = window
        self._vault = vault
        self._uow = uow
        self._clock = clock
        self._lock = threading.Lock()
        self._accounts: dict[int, TcgPlusAccount] | None = None
        """Signed-in players; read from the vault on first use."""
        self._renewing: dict[int, threading.Lock] = {}
        """Per player, held while their TCG+ session is renewed (``_renewed``)."""
        self._entered: dict[int, frozenset[int]] = {}
        """Per player, the events entered; missing until read from TCG+."""

    # ------------------------------------------------------------- accounts

    def accounts(self) -> dict[int, TcgPlusAccount]:
        """Signed-in saved players and their accounts. Raises ``SecretVaultError``."""
        if self._accounts is None:
            with self._uow() as uow:
                ids = [p.id for p in uow.players.all() if p.id is not None]
            with self._lock:  # read under the lock: a sign-in or sign-out on another thread meanwhile can't be lost
                if self._accounts is None:
                    found = {}
                    for player_id in ids:
                        if self._vault.get(tcg_plus_token(player_id)):
                            found[player_id] = _account(self._vault.get(tcg_plus_account(player_id)))
                    self._accounts = found
        with self._lock:
            return dict(self._accounts)

    def account(self, player_id: int) -> TcgPlusAccount | None:
        return self.accounts().get(player_id)

    def sign_in_with_token(self, player_id: int, token: str) -> TcgPlusAccount:
        """Use a session token copied from the TCG+ site.

        Raises ``SignedOutError`` when TCG+ doesn't accept it, ``AccountTakenError`` when another player uses it.
        """
        token = token.strip()
        account = self._api.account(token)
        self._keep(player_id, Session(token, account))
        self._refresh_player(player_id)
        return account

    def sign_in_with_window(self, player_id: int, over: Area | None = None) -> TcgPlusAccount | None:
        """Open the sign-in window (centred ``over`` the app) and use the token read from it; ``None`` when it
        was closed first.

        Raises ``SignInWindowError`` when the window can't be shown, then as ``sign_in_with_token``.
        """
        token = self._window.capture(over)
        if token is None:
            logger.info("player %d not signed in: the sign-in window was closed", player_id)
            return None
        return self.sign_in_with_token(player_id, token)

    def close_sign_in_window(self) -> None:
        """Close the sign-in window if one is open (``sign_in_with_window`` then returns ``None``)."""
        self._window.close()

    def sign_out(self, player_id: int) -> None:
        """Forget the player's session (also when the player is deleted). Safe when not signed in."""
        self._forget(player_id)
        logger.info("player %d signed out of TCG+", player_id)

    # ------------------------------------------------------------- entries

    def entered(self, player_id: int, event_id: int) -> bool | None:
        """Whether the player has entered the event; ``None`` when not known (signed out, not read yet)."""
        with self._lock:
            events = self._entered.get(player_id)
        return None if events is None else event_id in events

    def entered_by_anyone(self, event_id: int) -> bool:
        """Whether any signed-in player is entered in the event; entries not read yet count as not entered."""
        with self._lock:
            return any(event_id in events for events in self._entered.values())

    def refresh(self, stop: threading.Event | None = None) -> bool:
        """Read every signed-in player's entries from TCG+; returns whether any changed.

        Shaped as a background lookup: failures are logged, not raised.
        """
        try:
            players = list(self.accounts())
        except SecretVaultError as ex:  # a background lookup logs instead of raising
            logger.error("reading the TCG+ sessions failed: %s", ex)
            return False
        with self._lock:
            before = dict(self._entered)
        # one player after another on purpose: TCG+'s firewall answers bursts of calls with a 403 that locks every
        # player out for a while, and it is one quick call per player (side by side with the other lookups anyway)
        for player_id in players:
            if stop is not None and stop.is_set():
                break
            self._refresh_player(player_id)
        with self._lock:
            return self._entered != before

    def enter(self, player_id: int, event_id: int) -> EntryResult | Questionnaire:
        """A click on the player's chip: enter the player, or, when the event asks a questionnaire first, its
        questions (to answer, then ``register``). As ``register`` otherwise.
        """
        ready = self._prepare(player_id, event_id)
        if isinstance(ready, Questionnaire) and ready.questions:
            logger.info("player %d, TCG+ event %d: %d question(s) to answer", player_id, event_id, len(ready.questions))
            return ready
        return ready if isinstance(ready, EntryResult) else self._send(player_id, event_id, ())

    def register(self, player_id: int, event_id: int, answers: Sequence[Answer] = ()) -> EntryResult:
        """Enter the player with these answers to the event's questionnaire, unless the event's conditions say
        the app can't, a required question is left unanswered (``MISSING_ANSWERS``), or TCG+ already lists the
        entry (read first when the player's entries aren't known yet, as right after the app starts).

        Answers to questions the event no longer asks are dropped. Raises ``SignedOutError`` / ``SourceError``.
        """
        ready = self._prepare(player_id, event_id)
        if isinstance(ready, EntryResult):
            return ready
        asked = {q.id: q for q in ready.questions}
        fresh = (Answer(asked[a.question.id], a.values) for a in answers if a.question.id in asked)
        given = tuple(a for a in fresh if answered(a))  # against the question as asked now: its options may differ
        missing = missing_answers(ready.questions, given)
        if missing:
            logger.info(
                "player %d not entered in TCG+ event %d: %d required question(s) unanswered",
                player_id,
                event_id,
                len(missing),
            )
            return EntryResult(EntryOutcome.MISSING_ANSWERS)
        return self._send(player_id, event_id, given)

    def warm_up(self, player_id: int, event_id: int) -> EntryConditions:
        """Read the event's entry conditions with the player's session, renewing it now if TCG+ turned it down, so
        no renewal is left for the opening second. Raises ``SignedOutError`` / ``SourceError``."""
        return self._call(player_id, lambda token: self._api.conditions(token, event_id))

    def server_clock(self) -> tuple[dt.datetime, dt.datetime] | None:
        """TCG+'s time by its last answer on this thread, and the PC's UTC time when it arrived."""
        return self._api.server_clock()

    def fire(self, player_id: int, event_id: int) -> EntryResult:
        """Send the entry and nothing else: the conditions were read at ``warm_up``, and every call saved at the
        opening second is time won. ``ALREADY_ENTERED`` without a call when TCG+ already lists the entry.

        Raises ``SignedOutError`` / ``SourceError``."""
        if self.entered(player_id, event_id) is True:
            return EntryResult(EntryOutcome.ALREADY_ENTERED)
        return self._send(player_id, event_id, ())

    def cancel(self, player_id: int, event_id: int) -> EntryResult:
        """Withdraw the player from the event. Raises ``SignedOutError`` / ``SourceError``."""
        result = self._call(player_id, lambda token: self._api.cancel(token, event_id))
        logger.info("player %d, TCG+ event %d: %s %s", player_id, event_id, result.outcome, result.detail)
        if result.outcome in (EntryOutcome.CANCELLED, EntryOutcome.NOT_ENTERED):
            self._mark(player_id, event_id, False)
        return result

    def cancel_on_site(self, player_id: int, event_id: int, url: str, over: Area | None = None) -> EntryResult:
        """For a cancel TCG+ won't take from the app (``CANCEL_ON_SITE``): show the event's TCG+ page ``url`` in
        the TCG+ window (centred ``over`` the app), signed in as the player, for the user to cancel there; once
        it closes, read from TCG+ whether the entry is gone (``CANCELLED`` or ``STILL_ENTERED``).

        Raises ``SignInWindowError``, ``SignedOutError`` / ``SourceError``.
        """
        token = self._vault.get(tcg_plus_token(player_id))
        if not token:
            raise SignedOutError(f"player {player_id} is not signed in to TCG+")
        held = self._window.visit(token, url, over)
        if held and held != token:
            self._vault.set(tcg_plus_token(player_id), held)
            logger.info("player %d's TCG+ session was renewed in the TCG+ window", player_id)
        entered = frozenset(self._call(player_id, self._api.entered))
        with self._lock:
            self._entered[player_id] = entered
        result = EntryResult(EntryOutcome.STILL_ENTERED if event_id in entered else EntryOutcome.CANCELLED)
        logger.info("player %d, TCG+ event %d, after the TCG+ window: %s", player_id, event_id, result.outcome)
        return result

    # ------------------------------------------------------------- internals

    def _prepare(self, player_id: int, event_id: int) -> EntryResult | Questionnaire:
        """Before entering: why not (already entered, or the event's conditions), else what the event asks."""
        if self.entered(player_id, event_id) is None:
            entered = frozenset(self._call(player_id, self._api.entered))
            with self._lock:
                self._entered[player_id] = entered
            if event_id in entered:
                logger.info("player %d is already entered in TCG+ event %d; not entered again", player_id, event_id)
                return EntryResult(EntryOutcome.ALREADY_ENTERED)
        conditions = self._call(player_id, lambda token: self._api.conditions(token, event_id))
        blocked = entry_blocker(conditions, self._clock())
        if blocked is not None:
            logger.info("player %d not entered in TCG+ event %d: %s", player_id, event_id, blocked.outcome)
            return blocked
        return conditions.questionnaire

    def _send(self, player_id: int, event_id: int, answers: tuple[Answer, ...]) -> EntryResult:
        """Enter the player on TCG+ with these answers (counted in the log, never written there)."""
        result = self._call(player_id, lambda token: self._api.register(token, event_id, answers))
        logger.info(
            "player %d, TCG+ event %d, %d answer(s): %s %s",
            player_id,
            event_id,
            len(answers),
            result.outcome,
            result.detail,
        )
        if result.outcome.entered:
            self._mark(player_id, event_id, True)
        if result.outcome is EntryOutcome.TIME_CLASH:
            return self._clash(player_id, event_id)
        return result

    def _clash(self, player_id: int, event_id: int) -> EntryResult:
        """``TIME_CLASH``, naming the player's entry it clashes with: read from TCG+ again, then the one starting
        within ``CLASH_WINDOW`` of the event among the store events the app has. Unnamed when it has none."""
        try:
            entered = frozenset(self._call(player_id, self._api.entered))
        except SourceError as ex:
            logger.warning("player %d's TCG+ entries unreadable to name the clash: %s", player_id, ex)
            with self._lock:
                entered = self._entered.get(player_id, frozenset())
        else:
            with self._lock:
                self._entered[player_id] = entered
        with self._uow() as uow:
            events = {s.event.id: s.event for s in uow.store_events.tracked()}
        target = events.get(event_id)
        if target is None:
            logger.info("TCG+ event %d is not among the store events; its clash is left unnamed", event_id)
            return EntryResult(EntryOutcome.TIME_CLASH)
        others = [
            events[i]
            for i in entered
            if i != event_id and i in events and abs(events[i].starts_at - target.starts_at) <= CLASH_WINDOW
        ]
        if not others:
            logger.info(
                "player %d's entry clashing with TCG+ event %d is not among the store events", player_id, event_id
            )
            return EntryResult(EntryOutcome.TIME_CLASH)
        other = min(others, key=lambda e: abs(e.starts_at - target.starts_at))
        logger.info("player %d, TCG+ event %d clashes with their entry in event %d", player_id, event_id, other.id)
        when = format_date(other.starts_at, "weekday_day_month_time")
        return EntryResult(EntryOutcome.TIME_CLASH, t("entry.clash_with", store=other.store_name, when=when))

    def _call[T](self, player_id: int, request: Callable[[str], T]) -> T:
        """Run ``request`` with the player's token, renewing it once if TCG+ turns it down."""
        token = self._vault.get(tcg_plus_token(player_id))
        if not token:
            raise SignedOutError(f"player {player_id} is not signed in to TCG+")
        try:
            return request(token)
        except SignedOutError:
            logger.info("TCG+ turned player %d's session down; renewing it", player_id)
        try:
            token = self._renewed(player_id, token)
            return request(token)
        except SignedOutError:
            self._forget(player_id)
            logger.warning("player %d's TCG+ session expired; signed out", player_id)
            raise

    def _renewed(self, player_id: int, refused: str) -> str:
        """A new token for one refused; one renewal per player at a time, so a call that was refused while another
        was renewing takes the token that one got instead of renewing the old token again."""
        with self._lock:
            renewing = self._renewing.setdefault(player_id, threading.Lock())
        with renewing:
            current = self._vault.get(tcg_plus_token(player_id))
            if current and current != refused:
                logger.debug("player %d's TCG+ session was already renewed", player_id)
                return current
            token = self._api.renew(refused)
            self._vault.set(tcg_plus_token(player_id), token)
            return token

    def _refresh_player(self, player_id: int) -> None:
        try:
            entered = frozenset(self._call(player_id, self._api.entered))
        except SignedOutError:
            return  # already forgotten by _call
        except SourceError as ex:
            logger.warning("reading player %d's TCG+ entries failed: %s", player_id, ex)
            return
        except SecretVaultError as ex:  # the credential store, for this player only: the others still refresh
            logger.error("reading player %d's TCG+ session failed: %s", player_id, ex)
            return
        with self._lock:
            self._entered[player_id] = entered
        logger.info("TCG+: player %d entered in %d upcoming event(s)", player_id, len(entered))

    def _mark(self, player_id: int, event_id: int, entered: bool) -> None:
        with self._lock:
            known = self._entered.get(player_id, frozenset())
            self._entered[player_id] = known | {event_id} if entered else known - {event_id}

    def _keep(self, player_id: int, session: Session) -> None:
        account = session.account
        if account.account_id:
            other = next(
                (p for p, a in self.accounts().items() if p != player_id and a.account_id == account.account_id), None
            )
            if other is not None:
                logger.warning("TCG+ account for player %d is already player %d's; not kept", player_id, other)
                raise AccountTakenError(other)
        self._vault.set(tcg_plus_token(player_id), session.token)
        stored = json.dumps({"name": account.player_name, "id": account.account_id})
        self._vault.set(tcg_plus_account(player_id), stored)
        self.accounts()  # loaded, so the new account joins the others
        with self._lock:
            if (
                self._accounts is not None
            ):  # loaded just above; in place: a sign-out meanwhile on another thread stays done
                self._accounts[player_id] = account
            self._entered.pop(player_id, None)
        logger.info("player %d signed in to TCG+", player_id)

    def _forget(self, player_id: int) -> None:
        self._vault.set(tcg_plus_token(player_id), "")
        self._vault.set(tcg_plus_account(player_id), "")
        with self._lock:
            if self._accounts is not None:
                self._accounts.pop(player_id, None)
            self._entered.pop(player_id, None)


def _account(stored: str) -> TcgPlusAccount:
    """The account kept beside a token (``{"name", "id"}``); a damaged entry still counts as signed in."""
    try:
        data = json.loads(stored) if stored else {}
    except ValueError:
        logger.warning("a saved TCG+ account entry is unreadable; showing it without a name")
        data = {}
    if not isinstance(data, dict):
        data = {}
    return TcgPlusAccount(str(data.get("name") or ""), str(data.get("id") or ""))
