#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.770521
Revised: 2026/10/27 16:16:21.043057

StoreEntries: signing each saved player in to their own TCG+ account (from
the sign-in window or a pasted session token), keeping the sessions apart, and entering or
withdrawing them from store events, against a fake of TCG+.
"""

import datetime as dt
import json
import threading
from dataclasses import dataclass

import pytest

from bounty_board.application.players import Players
from bounty_board.application.ports.settings import SecretVaultError, tcg_plus_account, tcg_plus_token
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store_entries import Area, SignedOutError, SignInWindowError
from bounty_board.application.store_entries import AccountTakenError, StoreEntries
from bounty_board.domain.store_entries import EntryConditions, EntryOutcome, EntryResult, TcgPlusAccount

RAN = TcgPlusAccount("Ran", "bnid-1")
ANA = TcgPlusAccount("Ana", "bnid-2")


@dataclass
class Two:
    ran: int
    ana: int


@pytest.fixture
def two(uow, clock):
    players = Players(uow, clock)
    return Two(players.add().id, players.add().id)


def _keep(wired, player_id: int, token: str, account: TcgPlusAccount) -> None:
    wired.vault.set(tcg_plus_token(player_id), token)
    wired.vault.set(tcg_plus_account(player_id), json.dumps({"name": account.player_name, "id": account.account_id}))


@pytest.fixture
def signed_in(wired, two):
    """Ran signed in as token-1; Ana not signed in."""
    _keep(wired, two.ran, "token-1", RAN)
    return wired


# ---------------------------------------------------------------- signing in


def test_a_pasted_token_keeps_the_session_and_reads_entries(wired, two):
    wired.tcg_plus.entries = {"bnid-1": {5, 6}}
    assert wired.entries.sign_in_with_token(two.ran, "  token-1 \n") == RAN
    assert wired.vault.get(tcg_plus_token(two.ran)) == "token-1"
    assert wired.entries.accounts() == {two.ran: RAN}
    assert wired.entries.entered(two.ran, 5) is True and wired.entries.entered(two.ran, 7) is False
    assert wired.entries.entered(two.ana, 5) is None


def test_two_players_two_accounts(wired, two):
    assert wired.entries.sign_in_with_token(two.ran, "token-1") == RAN
    assert wired.entries.sign_in_with_token(two.ana, "token-2") == ANA
    assert wired.entries.accounts() == {two.ran: RAN, two.ana: ANA}


def test_a_token_for_another_players_account_is_refused(signed_in, two):
    with pytest.raises(AccountTakenError) as taken:
        signed_in.entries.sign_in_with_token(two.ana, "token-1")  # token-1 is Ran's account
    assert taken.value.player_id == two.ran
    assert signed_in.entries.accounts() == {two.ran: RAN}
    assert signed_in.vault.get(tcg_plus_token(two.ana)) == ""


def test_signing_the_same_player_in_again_is_allowed(wired, two):
    wired.entries.sign_in_with_token(two.ran, "token-1")
    assert wired.entries.sign_in_with_token(two.ran, "token-1") == RAN


def test_accounts_without_an_id_cant_be_compared_so_both_are_kept(wired, two):
    wired.tcg_plus.accounts["token-1"] = TcgPlusAccount("Ran")
    wired.entries.sign_in_with_token(two.ran, "token-1")
    wired.entries.sign_in_with_token(two.ana, "token-2")
    assert set(wired.entries.accounts()) == {two.ran, two.ana}


def test_a_token_is_not_kept_when_tcg_plus_is_down(wired, two):
    wired.tcg_plus.down = SourceError("offline")
    with pytest.raises(SourceError):
        wired.entries.sign_in_with_token(two.ran, "token-1")
    assert wired.vault.values == {}


def test_a_pasted_token_tcg_plus_refuses_is_not_kept(wired, two):
    with pytest.raises(SignedOutError):
        wired.entries.sign_in_with_token(two.ran, "nonsense")
    assert wired.vault.values == {}


def test_the_sign_in_window_signs_the_player_in(wired, two):
    wired.tcg_plus.entries = {"bnid-1": {5}}
    over = Area(10, 20, 800, 600)
    assert wired.entries.sign_in_with_window(two.ran, over) == RAN
    assert wired.sign_in_window.opened == [over]
    assert wired.vault.get(tcg_plus_token(two.ran)) == "token-1" and wired.entries.entered(two.ran, 5) is True


def test_a_sign_in_window_closed_first_signs_nobody_in(wired, two):
    wired.sign_in_window.token = None
    assert wired.entries.sign_in_with_window(two.ran) is None
    assert wired.sign_in_window.opened == [None] and wired.vault.values == {}


def test_a_sign_in_window_that_fails_says_so(wired, two):
    wired.sign_in_window.error = SignInWindowError("no WebView2")
    with pytest.raises(SignInWindowError):
        wired.entries.sign_in_with_window(two.ran)
    assert wired.vault.values == {}


def test_the_sign_in_window_refuses_another_players_account(signed_in, two):
    with pytest.raises(AccountTakenError):
        signed_in.entries.sign_in_with_window(two.ana)  # the window reads Ran's token-1
    assert signed_in.vault.get(tcg_plus_token(two.ana)) == ""


def test_a_token_from_the_window_tcg_plus_refuses_is_not_kept(wired, two):
    wired.sign_in_window.token = "nonsense"
    with pytest.raises(SignedOutError):
        wired.entries.sign_in_with_window(two.ran)
    assert wired.vault.values == {}


def test_closing_the_sign_in_window(wired):
    wired.entries.close_sign_in_window()
    assert wired.sign_in_window.closed == 1


def test_sign_out_forgets_only_that_player(wired, two):
    _keep(wired, two.ran, "token-1", RAN)
    _keep(wired, two.ana, "token-2", ANA)
    wired.tcg_plus.entries = {"bnid-1": {5}, "bnid-2": {5}}
    wired.entries.refresh()
    wired.entries.sign_out(two.ran)
    assert wired.entries.accounts() == {two.ana: ANA}
    assert wired.entries.entered(two.ran, 5) is None and wired.entries.entered(two.ana, 5) is True
    assert wired.vault.get(tcg_plus_token(two.ran)) == "" and wired.vault.get(tcg_plus_account(two.ran)) == ""


def test_saved_sessions_are_found_after_a_restart(wired, two, uow, clock):
    _keep(wired, two.ana, "token-2", ANA)
    fresh = StoreEntries(wired.tcg_plus, wired.sign_in_window, wired.vault, uow, clock)
    assert fresh.accounts() == {two.ana: ANA}


def test_a_damaged_account_entry_still_counts_as_signed_in(wired, two, uow, clock):
    wired.vault.set(tcg_plus_token(two.ana), "token-2")
    wired.vault.set(tcg_plus_account(two.ana), "{not json")
    fresh = StoreEntries(wired.tcg_plus, wired.sign_in_window, wired.vault, uow, clock)
    assert fresh.accounts() == {two.ana: TcgPlusAccount("")}


def test_sessions_of_deleted_players_are_ignored(wired, two, uow, clock):
    _keep(wired, 999, "token-2", ANA)
    fresh = StoreEntries(wired.tcg_plus, wired.sign_in_window, wired.vault, uow, clock)
    assert fresh.accounts() == {}


# ---------------------------------------------------------------- the session


def test_signed_out_nothing_is_tried(wired, two):
    with pytest.raises(SignedOutError):
        wired.entries.register(two.ran, 5)
    assert wired.tcg_plus.calls == []


def test_a_turned_down_token_is_renewed_once_and_kept(signed_in, two):
    signed_in.tcg_plus.valid = {"token-2"}
    signed_in.tcg_plus.renewals = {"token-1": "token-1b"}
    assert signed_in.entries.register(two.ran, 5).outcome is EntryOutcome.REGISTERED
    assert signed_in.vault.get(tcg_plus_token(two.ran)) == "token-1b"


def test_a_session_that_cant_be_renewed_signs_that_player_out(signed_in, two):
    _keep(signed_in, two.ana, "token-2", ANA)
    signed_in.tcg_plus.valid = {"token-2"}
    with pytest.raises(SignedOutError):
        signed_in.entries.register(two.ran, 5)
    assert signed_in.entries.accounts() == {two.ana: ANA} and signed_in.tcg_plus.calls == []


def test_a_renewed_token_turned_down_again_signs_out(signed_in, two):
    signed_in.tcg_plus.valid = set()
    signed_in.tcg_plus.renewals = {"token-1": "token-1b"}
    original = signed_in.tcg_plus.renew

    def renew_but_reject(token):
        fresh = original(token)
        signed_in.tcg_plus.valid.discard(fresh)
        return fresh

    signed_in.tcg_plus.renew = renew_but_reject
    with pytest.raises(SignedOutError):
        signed_in.entries.register(two.ran, 5)
    assert signed_in.entries.accounts() == {}


# ---------------------------------------------------------------- entering


def test_register_enters_that_player_with_their_own_account(wired, two):
    _keep(wired, two.ran, "token-1", RAN)
    _keep(wired, two.ana, "token-2", ANA)
    assert wired.entries.register(two.ana, 5) == EntryResult(EntryOutcome.REGISTERED)
    assert wired.tcg_plus.calls == [("register", "Ana", 5)]
    assert wired.entries.entered(two.ana, 5) is True and not wired.entries.entered(two.ran, 5)


def test_the_waiting_list_counts_as_entered(signed_in, two):
    signed_in.tcg_plus.answer = EntryResult(EntryOutcome.WAITLISTED)
    assert signed_in.entries.register(two.ran, 5).outcome is EntryOutcome.WAITLISTED
    assert signed_in.entries.entered(two.ran, 5) is True


@pytest.mark.parametrize(
    "answer", [EntryResult(EntryOutcome.REFUSED, "penalty user"), EntryResult(EntryOutcome.NEEDS_ADDRESS)]
)
def test_a_refusal_leaves_the_event_not_entered(signed_in, two, answer):
    signed_in.tcg_plus.answer = answer
    assert signed_in.entries.register(two.ran, 5) == answer
    assert not signed_in.entries.entered(two.ran, 5)


def test_a_blocked_event_is_never_sent(signed_in, two, clock):
    signed_in.tcg_plus.conditions_for = {
        5: EntryConditions(questionnaire=True),
        6: EntryConditions(opens_at=clock.now + dt.timedelta(hours=1)),
    }
    assert signed_in.entries.register(two.ran, 5).outcome is EntryOutcome.NEEDS_SITE
    assert signed_in.entries.register(two.ran, 6).outcome is EntryOutcome.NOT_OPEN
    assert signed_in.tcg_plus.calls == []


def test_registration_opens_on_the_clock(signed_in, two, clock):
    signed_in.tcg_plus.conditions_for = {6: EntryConditions(opens_at=clock.now + dt.timedelta(hours=1))}
    clock.advance(hours=1)
    assert signed_in.entries.register(two.ran, 6).outcome is EntryOutcome.REGISTERED


def test_cancel_withdraws_and_unmarks(signed_in, two):
    signed_in.entries.register(two.ran, 5)
    assert signed_in.entries.cancel(two.ran, 5).outcome is EntryOutcome.CANCELLED
    assert signed_in.entries.entered(two.ran, 5) is False and signed_in.tcg_plus.calls[-1] == ("cancel", "Ran", 5)


def test_a_refused_cancellation_keeps_the_entry(signed_in, two):
    signed_in.entries.register(two.ran, 5)
    signed_in.tcg_plus.cancel = lambda token, event_id: EntryResult(EntryOutcome.REFUSED, "too late")
    assert signed_in.entries.cancel(two.ran, 5).outcome is EntryOutcome.REFUSED
    assert signed_in.entries.entered(two.ran, 5) is True


def test_a_cancellation_left_to_the_site_keeps_the_entry(signed_in, two):
    signed_in.entries.register(two.ran, 5)
    signed_in.tcg_plus.cancel_answer = EntryResult(EntryOutcome.CANCEL_ON_SITE)
    assert signed_in.entries.cancel(two.ran, 5).outcome is EntryOutcome.CANCEL_ON_SITE
    assert signed_in.entries.entered(two.ran, 5) is True


def test_an_entry_made_before_the_app_knew_is_not_entered_again(signed_in, two):
    signed_in.tcg_plus.entries = {"bnid-1": {5}}  # entered on the site; the app hasn't read the entries yet
    assert signed_in.entries.entered(two.ran, 5) is None
    assert signed_in.entries.register(two.ran, 5).outcome is EntryOutcome.ALREADY_ENTERED
    assert signed_in.tcg_plus.calls == [] and signed_in.entries.entered(two.ran, 5) is True


def test_unknown_entries_are_read_once_before_registering(signed_in, two):
    signed_in.tcg_plus.entries = {"bnid-1": {6}}
    assert signed_in.entries.register(two.ran, 5).outcome is EntryOutcome.REGISTERED
    assert signed_in.entries.entered(two.ran, 6) is True and signed_in.entries.entered(two.ran, 5) is True


def test_reading_unknown_entries_failing_is_raised_without_registering(signed_in, two):
    signed_in.tcg_plus.down = SourceError("offline")
    with pytest.raises(SourceError, match="offline"):
        signed_in.entries.register(two.ran, 5)
    assert signed_in.tcg_plus.calls == [] and signed_in.entries.entered(two.ran, 5) is None


# ---------------------------------------------------------------- cancelling on the TCG+ page

URL = "https://www.bandai-tcg-plus.com/event/5"


def _cancels_on_the_page(wired, account_id: str = "bnid-1", event_id: int = 5):
    """What the user does in the TCG+ window: cancel the entry there."""
    return lambda: wired.tcg_plus.entries[account_id].discard(event_id)


def test_the_page_opens_signed_in_as_the_player_and_a_cancel_there_is_seen(signed_in, two):
    signed_in.entries.register(two.ran, 5)
    signed_in.sign_in_window.on_visit = _cancels_on_the_page(signed_in)
    over = Area(1, 2, 3, 4)
    assert signed_in.entries.cancel_on_site(two.ran, 5, URL, over) == EntryResult(EntryOutcome.CANCELLED)
    assert signed_in.sign_in_window.visits == [("token-1", URL)] and signed_in.sign_in_window.opened == [over]
    assert signed_in.entries.entered(two.ran, 5) is False


def test_closing_the_page_without_cancelling_keeps_the_entry(signed_in, two):
    signed_in.entries.register(two.ran, 5)
    assert signed_in.entries.cancel_on_site(two.ran, 5, URL).outcome is EntryOutcome.STILL_ENTERED
    assert signed_in.entries.entered(two.ran, 5) is True


def test_a_session_the_site_renewed_is_kept(signed_in, two, caplog):
    signed_in.entries.register(two.ran, 5)
    signed_in.tcg_plus.accounts["token-1b"] = RAN
    signed_in.tcg_plus.valid = {"token-1b"}  # the site renewed it, so the old one is gone
    signed_in.sign_in_window.held = "token-1b"
    assert signed_in.entries.cancel_on_site(two.ran, 5, URL).outcome is EntryOutcome.STILL_ENTERED
    assert signed_in.vault.get(tcg_plus_token(two.ran)) == "token-1b"
    assert "token-1b" not in caplog.text


def test_cancelling_on_the_page_needs_a_session(signed_in, two):
    with pytest.raises(SignedOutError):
        signed_in.entries.cancel_on_site(two.ana, 5, URL)
    assert signed_in.sign_in_window.visits == []


def test_a_page_window_that_cannot_open_is_raised(signed_in, two):
    signed_in.sign_in_window.error = SignInWindowError("no WebView2")
    with pytest.raises(SignInWindowError):
        signed_in.entries.cancel_on_site(two.ran, 5, URL)


def test_tcg_plus_down_after_the_page_is_raised_and_the_entry_kept(signed_in, two):
    signed_in.entries.register(two.ran, 5)
    signed_in.sign_in_window.on_visit = lambda: setattr(signed_in.tcg_plus, "down", SourceError("offline"))
    with pytest.raises(SourceError, match="offline"):
        signed_in.entries.cancel_on_site(two.ran, 5, URL)
    assert signed_in.entries.entered(two.ran, 5) is True


def test_tcg_plus_down_is_raised_to_the_caller(signed_in, two):
    signed_in.tcg_plus.down = SourceError("offline")
    with pytest.raises(SourceError, match="offline"):
        signed_in.entries.register(two.ran, 5)


# ---------------------------------------------------------------- refresh


def test_refresh_reads_every_players_entries_and_says_whether_they_changed(wired, two):
    _keep(wired, two.ran, "token-1", RAN)
    _keep(wired, two.ana, "token-2", ANA)
    assert wired.entries.entered(two.ran, 5) is None
    wired.tcg_plus.entries = {"bnid-1": {5}, "bnid-2": {6}}
    assert wired.entries.refresh() is True
    assert wired.entries.entered(two.ran, 5) and wired.entries.entered(two.ana, 6)
    assert not wired.entries.entered(two.ana, 5)
    assert wired.entries.refresh() is False


def test_refresh_with_nobody_signed_in_does_nothing(wired, two):
    assert wired.entries.refresh() is False and wired.entries.entered(two.ran, 5) is None


def test_refresh_logs_tcg_plus_being_down_and_keeps_what_it_knew(signed_in, two, caplog):
    signed_in.tcg_plus.entries = {"bnid-1": {5}}
    signed_in.entries.refresh()
    signed_in.tcg_plus.down = SourceError("offline")
    assert signed_in.entries.refresh() is False and signed_in.entries.entered(two.ran, 5) is True
    assert f"reading player {two.ran}'s TCG+ entries failed: offline" in caplog.text


def test_refresh_on_an_expired_session_signs_out(signed_in, two):
    signed_in.tcg_plus.entries = {"bnid-1": {5}}
    signed_in.entries.refresh()
    signed_in.tcg_plus.valid = set()
    assert signed_in.entries.refresh() is True
    assert signed_in.entries.accounts() == {} and signed_in.entries.entered(two.ran, 5) is None


def test_refresh_honours_the_stop_flag(signed_in, two):
    stop = threading.Event()
    stop.set()
    signed_in.tcg_plus.entries = {"bnid-1": {5}}
    assert signed_in.entries.refresh(stop) is False and signed_in.entries.entered(two.ran, 5) is None


def test_refresh_logs_an_unreadable_vault(signed_in, caplog):
    def broken(name):
        raise SecretVaultError("locked")

    signed_in.vault.get = broken
    assert signed_in.entries.refresh() is False
    assert "reading the TCG+ sessions failed: locked" in caplog.text


def test_the_scheduler_refreshes_entries_after_lookups(signed_in, two):
    signed_in.tcg_plus.entries = {"bnid-1": {5}}
    seen = []
    signed_in.scheduler.subscribe(lambda: seen.append(1))
    signed_in.scheduler._start_lookups()
    signed_in.scheduler._lookup_thread.join(10)
    assert signed_in.entries.entered(two.ran, 5) is True and seen


def test_tokens_never_reach_the_log(wired, two, caplog):
    caplog.set_level("DEBUG")
    wired.entries.sign_in_with_token(two.ran, "token-1")
    wired.entries.register(two.ran, 5)
    assert "token-1" not in caplog.text
