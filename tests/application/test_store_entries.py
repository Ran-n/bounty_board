#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.770521
Revised: 2026/11/21 18:34:27.152185

StoreEntries: signing each saved player in to their own TCG+ account (from
the sign-in window or a pasted session token), keeping the sessions apart, and entering or
withdrawing them from store events, against a fake of TCG+.
"""

import datetime as dt
import json
import logging
import threading
from dataclasses import dataclass

import pytest

from bounty_board.application.players import Players
from bounty_board.application.ports.settings import SecretVaultError, tcg_plus_account, tcg_plus_token
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store_entries import Area, SignedOutError, SignInWindowError
from bounty_board.application.store_entries import AccountTakenError, StoreEntries
from bounty_board.domain.store_entries import (
    Answer,
    EntryConditions,
    EntryOutcome,
    EntryResult,
    Question,
    QuestionKind,
    Questionnaire,
    TcgPlusAccount,
)
from tests.fakes import HOME, MADRID, store_event

RAN = TcgPlusAccount("Ran", "bnid-1")
ANA = TcgPlusAccount("Ana", "bnid-2")
PLAYED = Question(11, QuestionKind.SINGLE, "Played before?", True, ("Yes", "No"))
COMMENT = Question(12, QuestionKind.TEXT, "Anything to add?")
ASKS = Questionnaire((PLAYED, COMMENT), "Thanks for applying.")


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


def test_entered_by_anyone_covers_every_signed_in_player(wired, two):
    wired.tcg_plus.entries = {"bnid-1": {5}, "bnid-2": {6}}
    assert wired.entries.entered_by_anyone(5) is False  # nobody's entries read yet
    wired.entries.sign_in_with_token(two.ran, "token-1")
    wired.entries.sign_in_with_token(two.ana, "token-2")
    assert [wired.entries.entered_by_anyone(i) for i in (5, 6, 7)] == [True, True, False]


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


def test_an_account_entry_that_is_not_an_object_still_counts_as_signed_in(wired, two, uow, clock):
    wired.vault.set(tcg_plus_token(two.ana), "token-2")
    wired.vault.set(tcg_plus_account(two.ana), '["Ana", "bnid-2"]')
    fresh = StoreEntries(wired.tcg_plus, wired.sign_in_window, wired.vault, uow, clock)
    assert fresh.account(two.ana) == TcgPlusAccount("") and fresh.account(two.ran) is None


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


@pytest.mark.regression
def test_two_calls_turned_down_together_renew_the_session_once(signed_in, two, monkeypatch):
    """Each call renewed the old token itself; TCG+ renews a token once, so the second renewal was refused and
    signed the player out while the first had just succeeded (a lookup and a chip click at the same time)."""
    api = signed_in.tcg_plus
    api.valid = {"token-2"}
    api.renewals = {"token-1": "token-1b"}
    both_refused = threading.Barrier(2)
    check = api._check

    def refused_together(token):
        if token == "token-1":  # each call's first request: both are turned down before either renews
            both_refused.wait(timeout=5)
        return check(token)

    monkeypatch.setattr(api, "_check", refused_together)
    outcomes = []
    calls = [
        threading.Thread(target=lambda e=e: outcomes.append(signed_in.entries.register(two.ran, e))) for e in (5, 6)
    ]
    for call in calls:
        call.start()
    for call in calls:
        call.join(10)
    assert [o.outcome for o in outcomes] == [EntryOutcome.REGISTERED] * 2
    assert signed_in.entries.accounts() == {two.ran: RAN}
    assert signed_in.vault.get(tcg_plus_token(two.ran)) == "token-1b"


@pytest.mark.regression
def test_a_sign_out_while_the_accounts_are_first_read_stays_done(signed_in, two, monkeypatch):
    """The accounts were read outside the lock: a sign-out meanwhile found nothing to drop yet, and the player then
    showed as signed in until the app restarted."""
    entries = signed_in.entries
    entries._accounts = None
    get, signing_out = signed_in.vault.get, []

    def signed_out_meanwhile(name):
        value = get(name)  # read while still signed in
        if not signing_out:
            signing_out.append(threading.Thread(target=entries._forget, args=(two.ran,)))
            signing_out[0].start()
            signing_out[0].join(0.2)  # it waits for the read to finish, then drops the player
        return value

    monkeypatch.setattr(signed_in.vault, "get", signed_out_meanwhile)
    entries.accounts()
    signing_out[0].join(5)
    assert entries.accounts() == {} and signed_in.vault.get(tcg_plus_token(two.ran)) == ""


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
        5: EntryConditions(questionnaire=Questionnaire(unsupported=True)),
        6: EntryConditions(opens_at=clock.now + dt.timedelta(hours=1)),
    }
    assert signed_in.entries.register(two.ran, 5).outcome is EntryOutcome.NEEDS_SITE
    assert signed_in.entries.register(two.ran, 6).outcome is EntryOutcome.NOT_OPEN
    assert signed_in.tcg_plus.calls == []


# ---------------------------------------------------------------- questionnaires


def test_entering_an_event_without_questions_registers_at_once(signed_in, two):
    assert signed_in.entries.enter(two.ran, 5) == EntryResult(EntryOutcome.REGISTERED)
    assert signed_in.tcg_plus.answers_for == {5: ()} and signed_in.entries.entered(two.ran, 5) is True


def test_entering_an_event_with_questions_hands_them_back_unsent(signed_in, two):
    signed_in.tcg_plus.conditions_for = {5: EntryConditions(questionnaire=ASKS)}
    assert signed_in.entries.enter(two.ran, 5) == ASKS
    assert signed_in.tcg_plus.calls == [] and signed_in.entries.entered(two.ran, 5) is False


@pytest.mark.parametrize(
    ("conditions", "outcome"),
    [
        (EntryConditions(questionnaire=Questionnaire((PLAYED,), unsupported=True)), EntryOutcome.NEEDS_SITE),
        (EntryConditions(questionnaire=ASKS, appliable=False), EntryOutcome.CLOSED),
    ],
)
def test_entering_a_blocked_event_says_why_before_any_question(signed_in, two, conditions, outcome):
    signed_in.tcg_plus.conditions_for = {5: conditions}
    assert signed_in.entries.enter(two.ran, 5).outcome is outcome


def test_entering_an_event_already_entered_asks_nothing(signed_in, two):
    signed_in.tcg_plus.entries = {"bnid-1": {5}}
    signed_in.tcg_plus.conditions_for = {5: EntryConditions(questionnaire=ASKS)}
    assert signed_in.entries.enter(two.ran, 5) == EntryResult(EntryOutcome.ALREADY_ENTERED)


def test_the_answers_go_with_the_entry(signed_in, two):
    signed_in.tcg_plus.conditions_for = {5: EntryConditions(questionnaire=ASKS)}
    answers = [Answer(PLAYED, ("No",)), Answer(COMMENT, ("First time!",))]
    assert signed_in.entries.register(two.ran, 5, answers).outcome is EntryOutcome.REGISTERED
    assert signed_in.tcg_plus.answers_for[5] == tuple(answers)


@pytest.mark.parametrize("answers", [[], [Answer(COMMENT, ("hi",))], [Answer(PLAYED, ("Maybe",))]])
def test_a_required_question_unanswered_is_never_sent(signed_in, two, answers):
    signed_in.tcg_plus.conditions_for = {5: EntryConditions(questionnaire=ASKS)}
    assert signed_in.entries.register(two.ran, 5, answers) == EntryResult(EntryOutcome.MISSING_ANSWERS)
    assert signed_in.tcg_plus.calls == []


def test_answers_to_a_questionnaire_that_changed_meanwhile_are_checked_again(signed_in, two):
    asked_now = Question(13, QuestionKind.SINGLE, "Played before?", True, ("Yes", "No"))
    signed_in.tcg_plus.conditions_for = {5: EntryConditions(questionnaire=Questionnaire((asked_now, COMMENT)))}
    stale = [Answer(PLAYED, ("Yes",)), Answer(COMMENT, ("hi",))]
    assert signed_in.entries.register(two.ran, 5, stale).outcome is EntryOutcome.MISSING_ANSWERS
    assert signed_in.tcg_plus.calls == []


def test_answers_take_the_question_as_tcg_plus_words_it_now(signed_in, two):
    reworded = Question(11, QuestionKind.SINGLE, "Have you played before?", True, ("Yes", "No"))
    signed_in.tcg_plus.conditions_for = {5: EntryConditions(questionnaire=Questionnaire((reworded,)))}
    signed_in.entries.register(two.ran, 5, [Answer(PLAYED, ("Yes",)), Answer(COMMENT, ("dropped",))])
    assert signed_in.tcg_plus.answers_for[5] == (Answer(reworded, ("Yes",)),)


def test_a_renewed_session_still_sends_the_answers(signed_in, two):
    signed_in.tcg_plus.conditions_for = {5: EntryConditions(questionnaire=ASKS)}
    signed_in.tcg_plus.valid = {"token-2"}
    signed_in.tcg_plus.renewals = {"token-1": "token-1b"}
    assert signed_in.entries.register(two.ran, 5, [Answer(PLAYED, ("Yes",))]).outcome is EntryOutcome.REGISTERED
    assert signed_in.tcg_plus.answers_for[5] == (Answer(PLAYED, ("Yes",)),)


def test_the_answers_are_counted_in_the_log_never_written(signed_in, two, caplog):
    signed_in.tcg_plus.conditions_for = {5: EntryConditions(questionnaire=ASKS)}
    with caplog.at_level("INFO", logger="bounty_board.application.store_entries"):
        signed_in.entries.register(two.ran, 5, [Answer(PLAYED, ("Yes",)), Answer(COMMENT, ("secret-ish",))])
    assert "2 answer(s)" in caplog.text and "secret-ish" not in caplog.text


def test_registration_opens_on_the_clock(signed_in, two, clock):
    signed_in.tcg_plus.conditions_for = {6: EntryConditions(opens_at=clock.now + dt.timedelta(hours=1))}
    clock.advance(hours=1)
    assert signed_in.entries.register(two.ran, 6).outcome is EntryOutcome.REGISTERED


def _listed(wired, settings, *events) -> None:
    """These store events, as the app has them after a search."""
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(*events)
    wired.stores.update()


CLASH = EntryResult(EntryOutcome.TIME_CLASH)
EIGHT_PM = dt.datetime(2026, 10, 10, 20, 0, tzinfo=MADRID)


def test_a_clash_names_the_entry_within_two_hours(signed_in, two, settings):
    _listed(
        signed_in,
        settings,
        store_event(1),
        store_event(
            2, store_id=20, store_name="Hobby Port", starts_at=dt.datetime(2026, 10, 10, 18, 30, tzinfo=MADRID)
        ),
        store_event(3, store_id=30, store_name="Far Away", starts_at=EIGHT_PM + dt.timedelta(hours=3)),
    )
    signed_in.tcg_plus.answer = CLASH
    signed_in.tcg_plus.entries = {"bnid-1": {2, 3}}
    result = signed_in.entries.register(two.ran, 1)
    assert result == EntryResult(EntryOutcome.TIME_CLASH, "Hobby Port, Sat 10 Oct · 18:30")
    assert signed_in.entries.entered(two.ran, 1) is False


def test_a_clash_names_the_closest_of_several(signed_in, two, settings):
    _listed(
        signed_in,
        settings,
        store_event(1),
        store_event(2, store_id=40, store_name="Early", starts_at=dt.datetime(2026, 10, 10, 15, 30, tzinfo=MADRID)),
        store_event(3, store_id=50, store_name="Close", starts_at=dt.datetime(2026, 10, 10, 17, 30, tzinfo=MADRID)),
    )
    signed_in.tcg_plus.answer = CLASH
    signed_in.tcg_plus.entries = {"bnid-1": {2, 3}}
    assert signed_in.entries.register(two.ran, 1).detail.startswith("Close,")


@pytest.mark.parametrize(
    ("listed", "entries"),
    [
        ((store_event(1),), {2}),  # the clashing entry isn't among the store events
        ((store_event(2, store_id=20, store_name="Hobby Port"),), {2}),  # the event entered isn't either
        ((store_event(1), store_event(2, starts_at=EIGHT_PM + dt.timedelta(hours=3))), {2}),  # nothing close
    ],
)
def test_a_clash_the_app_cant_place_stays_unnamed(signed_in, two, settings, listed, entries):
    _listed(signed_in, settings, *listed)
    signed_in.tcg_plus.answer = CLASH
    signed_in.tcg_plus.entries = {"bnid-1": entries}
    assert signed_in.entries.register(two.ran, 1) == CLASH


def test_a_clash_with_tcg_plus_gone_meanwhile_uses_the_entries_known(signed_in, two, settings, caplog):
    _listed(
        signed_in,
        settings,
        store_event(1),
        store_event(2, store_id=20, store_name="Hobby Port", starts_at=dt.datetime(2026, 10, 10, 18, 0, tzinfo=MADRID)),
    )
    signed_in.tcg_plus.entries = {"bnid-1": {2}}
    signed_in.entries.refresh()

    def clash_then_down(token, event_id, answers=()):
        signed_in.tcg_plus.down = SourceError("offline")
        return CLASH

    signed_in.tcg_plus.register = clash_then_down
    assert signed_in.entries.register(two.ran, 1).detail.startswith("Hobby Port,")
    assert "unreadable to name the clash" in caplog.text


def test_a_cancel_tcg_plus_has_no_entry_for_unmarks_it(signed_in, two):
    signed_in.tcg_plus.entries = {"bnid-1": {5}}
    signed_in.entries.refresh()
    signed_in.tcg_plus.cancel_answer = EntryResult(EntryOutcome.NOT_ENTERED)
    assert signed_in.entries.cancel(two.ran, 5).outcome is EntryOutcome.NOT_ENTERED
    assert signed_in.entries.entered(two.ran, 5) is False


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


@pytest.mark.regression
def test_refresh_goes_on_when_one_players_session_cant_be_read(wired, two, caplog):
    """A vault error on one player's token escaped ``refresh`` (documented as never raising) and the players after
    them were never refreshed."""
    _keep(wired, two.ran, "token-1", RAN)
    _keep(wired, two.ana, "token-2", ANA)
    wired.tcg_plus.entries = {"bnid-1": {5}, "bnid-2": {6}}
    wired.entries.accounts()  # loaded; only the later reads of a token fail
    get = wired.vault.get

    def locked_for_ran(name):
        if name == tcg_plus_token(two.ran):
            raise SecretVaultError("locked")
        return get(name)

    wired.vault.get = locked_for_ran
    with caplog.at_level(logging.ERROR, "bounty_board.application.store_entries"):
        assert wired.entries.refresh() is True
    assert wired.entries.entered(two.ana, 6) is True and wired.entries.entered(two.ran, 5) is None
    [record] = [r for r in caplog.records if "session failed" in r.getMessage()]
    assert record.name == "bounty_board.application.store_entries" and record.levelno == logging.ERROR
    assert f"player {two.ran}" in record.getMessage() and "locked" in record.getMessage()


def test_entered_waits_for_the_lock_the_other_readers_take(signed_in, two):
    signed_in.entries._lock.acquire()
    done = threading.Event()
    reader = threading.Thread(target=lambda: (signed_in.entries.entered(two.ran, 5), done.set()))
    try:
        reader.start()
        assert not done.wait(0.3)
    finally:
        signed_in.entries._lock.release()
    reader.join(5)
    assert done.is_set()


def test_the_scheduler_refreshes_entries_in_its_lookups(signed_in, two):
    signed_in.tcg_plus.entries = {"bnid-1": {5}}
    seen = []
    signed_in.scheduler.subscribe(lambda: seen.append(1))
    signed_in.scheduler._start_lookups()
    signed_in.scheduler._lookup_thread.join(10)
    assert signed_in.entries.entered(two.ran, 5) is True and seen


def test_entries_are_read_while_the_slow_lookups_still_run(signed_in, two, monkeypatch):
    """Regression: after a restart the entries waited ~70 s behind bot-walled ticket pages, so the Stores
    tab's registered filter showed nothing meanwhile. The lookups now run side by side: a lookup that is
    still busy holds nothing back."""
    signed_in.tcg_plus.entries = {"bnid-1": {5}}
    release = threading.Event()
    known_while_geocoding = []

    def geocode(stop):
        for _ in range(100):
            if signed_in.entries.entered(two.ran, 5):
                break
            release.wait(0.05)
        known_while_geocoding.append(signed_in.entries.entered(two.ran, 5))
        return False

    monkeypatch.setattr(signed_in.geocoding, "fill_missing", geocode)
    signed_in.scheduler._start_lookups()
    assert signed_in.scheduler.wait_for_lookups(10)
    assert known_while_geocoding == [True]


def test_tokens_never_reach_the_log(wired, two, caplog):
    caplog.set_level("DEBUG")
    wired.entries.sign_in_with_token(two.ran, "token-1")
    wired.entries.register(two.ran, 5)
    assert "token-1" not in caplog.text


def test_the_accounts_are_read_from_storage_once(signed_in, two, monkeypatch):
    signed_in.entries.accounts()
    monkeypatch.setattr(signed_in.entries, "_uow", lambda: pytest.fail("players read again"))
    assert signed_in.entries.accounts() == {two.ran: RAN}


def test_accounts_another_thread_loaded_first_are_kept(signed_in, two, monkeypatch):
    """Between the first look and the lock, another thread may have read them already: that read stands."""
    entries = signed_in.entries
    entries._accounts = None
    uow = entries._uow

    def loaded_meanwhile():
        entries._accounts = {two.ana: ANA}
        return uow()

    monkeypatch.setattr(entries, "_uow", loaded_meanwhile)
    assert entries.accounts() == {two.ana: ANA}


@pytest.mark.regression
def test_an_optional_answer_the_question_no_longer_offers_is_dropped(signed_in, two):
    """Answers were checked against the question as the window showed it, then sent with the question as TCG+
    asks it now: a choice it no longer offers went out."""
    shown = Question(14, QuestionKind.SINGLE, "T-shirt size?", False, ("S", "M"))
    asked_now = Question(14, QuestionKind.SINGLE, "T-shirt size?", False, ("L", "XL"))
    signed_in.tcg_plus.conditions_for = {5: EntryConditions(questionnaire=Questionnaire((asked_now,)))}
    assert signed_in.entries.register(two.ran, 5, [Answer(shown, ("M",))]).outcome is EntryOutcome.REGISTERED
    assert signed_in.tcg_plus.answers_for[5] == ()


# ---------------------------------------------------------------- automatic entries


def test_fire_sends_the_entry_and_reads_nothing_first(signed_in, two):
    signed_in.tcg_plus.reads.clear()
    assert signed_in.entries.fire(two.ran, 5) == EntryResult(EntryOutcome.REGISTERED)
    assert signed_in.tcg_plus.calls == [("register", "Ran", 5)] and signed_in.tcg_plus.reads == []
    assert signed_in.entries.entered(two.ran, 5) is True


def test_fire_for_an_entry_already_known_sends_nothing(signed_in, two):
    signed_in.tcg_plus.entries = {"bnid-1": {5}}
    signed_in.entries.refresh()
    assert signed_in.entries.fire(two.ran, 5) == EntryResult(EntryOutcome.ALREADY_ENTERED)
    assert signed_in.tcg_plus.calls == []


def test_warm_up_renews_a_refused_session_once(signed_in, two):
    signed_in.tcg_plus.valid.discard("token-1")
    signed_in.tcg_plus.renewals["token-1"] = "token-1b"
    signed_in.tcg_plus.conditions_for[5] = EntryConditions(opens_at=dt.datetime(2026, 11, 22, 9, 0, tzinfo=dt.UTC))
    conditions = signed_in.entries.warm_up(two.ran, 5)
    assert conditions.opens_at == dt.datetime(2026, 11, 22, 9, 0, tzinfo=dt.UTC)
    assert signed_in.vault.get(tcg_plus_token(two.ran)) == "token-1b"


def test_warm_up_of_a_player_not_signed_in_says_so(wired, two):
    with pytest.raises(SignedOutError):
        wired.entries.warm_up(two.ana, 5)
