#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.845641
Revised: 2026/11/21 18:34:27.004352

TCG+ account adapter against the API (mocked with respx): signing in,
renewing the session, entry conditions, entering, withdrawing and the list
of entries, with every refusal turned into an outcome or an error.
"""

import base64
import datetime as dt
import json
import logging
from pathlib import Path

import httpx
import pytest
import respx

from bounty_board.adapters.tcg_plus.account import (
    API_BASE_URL,
    AUTH_HEADER,
    CANCEL_REASON,
    ENTRIES_PAGE,
    MAX_ENTRY_PAGES,
    TcgPlusAccounts,
    account_id,
)
from bounty_board.application.ports.site import RefusedError, SiteLayoutError, SourceError
from bounty_board.application.ports.store_entries import SignedOutError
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

TOKEN = "jwt-abc"
EVENT = 8164001
MASTER = {"success": {"master": {"app_version": [{"logical_name": "app", "value": "2.63.1", "sort_order": 1}]}}}
FIXTURES = Path(__file__).parents[2] / "fixtures"
QUESTIONNAIRE = json.loads((FIXTURES / "tcg_plus_questionnaire.json").read_text(encoding="utf-8"))
"""A real ``before_application_questionnaire`` answer (event 6739627): two required radio questions."""
APPLY_ANSWERS = json.loads((FIXTURES / "tcg_plus_apply_answers.json").read_text(encoding="utf-8"))
"""The apply body the TCG+ site sends for that questionnaire, read from its code; TCG+ accepted it live (2026-10-28)."""
PLAYED = Question(144089, QuestionKind.SINGLE, "Have you played One Piece Card Game before?", True, ("Yes", "No"))
NOTICED = Question(
    144090,
    QuestionKind.SINGLE,
    "How did you notice this event?",
    True,
    (
        "Social Media",
        "Store information",
        "Friend",
        "Official Webpage (https://en.onepiece-cardgame.com/beginners/)",
        "Other",
    ),
)


@pytest.fixture
def api():
    with httpx.Client() as client:
        yield TcgPlusAccounts(client)


def ok(body: dict) -> httpx.Response:
    return httpx.Response(200, json={"success": {"code": 200, **body}})


def refused(status: int, **error) -> httpx.Response:
    return httpx.Response(status, json={"error": {"code": status, **error}})


def _event(**overrides) -> dict:
    return {
        "id": EVENT,
        "no_use_tcg_plus": False,
        "is_canceled": False,
        "team_count": 1,
        "is_mynumber_auth_entry": False,
        "event_application_face_recognition_setting": 0,
        "is_appliable_by_user": True,
        "apply_start_datetime": "2026-09-17T14:00:00+00:00",
    } | overrides


def _mock_event(event: dict, questionnaire: httpx.Response | None = None) -> None:
    respx.get(f"{API_BASE_URL}/user/event/{EVENT}").mock(return_value=ok({"event": event}))
    respx.get(f"{API_BASE_URL}/user/event/{EVENT}/before_application_questionnaire").mock(
        return_value=questionnaire or ok({"items": []})
    )


# ---------------------------------------------------------------- the account


def jwt(payload: dict) -> str:
    """A token shaped like TCG+'s (header.payload.signature, base64url without padding)."""
    body = base64.urlsafe_b64encode(json.dumps(payload).encode()).decode().rstrip("=")
    return f"eyJhbGciOiJIUzI1NiJ9.{body}.c2lnbmF0dXJl"


@respx.mock
def test_account_reads_the_account_from_the_token(api):
    token = jwt({"bnid": {"userID": 42}})
    route = respx.get(f"{API_BASE_URL}/user/profile").mock(return_value=ok({"player_name": "Ana"}))
    assert api.account(token) == TcgPlusAccount("Ana", "42")
    assert route.calls.last.request.headers[AUTH_HEADER] == token


@pytest.mark.parametrize("token", ["opaque", "a.!!!.c", jwt({"user": 1}), jwt({"bnid": "x"}), "a." + "e30" + ".c"])
def test_a_token_naming_no_account_gives_no_id(token, caplog):
    assert account_id(token) == ""
    assert "names no account" in caplog.text


@respx.mock
def test_renew_returns_the_fresh_token(api):
    route = respx.get(f"{API_BASE_URL}/user/register/refresh_token").mock(return_value=ok({"user_token": "jwt-new"}))
    assert api.renew(TOKEN) == "jwt-new"
    assert route.calls.last.request.headers[AUTH_HEADER] == TOKEN


@respx.mock
def test_401_means_signed_out(api):
    respx.get(f"{API_BASE_URL}/user/register/refresh_token").mock(return_value=refused(401))
    with pytest.raises(SignedOutError):
        api.renew(TOKEN)


@respx.mock
def test_account_finds_the_player_name_wherever_the_profile_keeps_it(api):
    respx.get(f"{API_BASE_URL}/user/profile").mock(return_value=ok({"profile": {"player": {"player_name": "Ran"}}}))
    assert api.account(TOKEN) == TcgPlusAccount("Ran")


@respx.mock
def test_account_without_a_name(api):
    respx.get(f"{API_BASE_URL}/user/profile").mock(return_value=ok({"profile": [{"other": 1}]}))
    assert api.account(TOKEN) == TcgPlusAccount("")


# ---------------------------------------------------------------- conditions


@respx.mock
def test_conditions_of_an_ordinary_event(api):
    _mock_event(_event())
    assert api.conditions(TOKEN, EVENT) == EntryConditions(
        opens_at=dt.datetime(2026, 9, 17, 14, tzinfo=dt.UTC), appliable=True
    )


@respx.mock
@pytest.mark.parametrize(
    ("overrides", "expected"),
    [
        ({"no_use_tcg_plus": True}, {"at_store": True}),
        ({"is_canceled": True}, {"event_cancelled": True}),
        ({"team_count": 3}, {"team": True}),
        ({"is_mynumber_auth_entry": True}, {"identity_check": True}),
        ({"event_application_face_recognition_setting": 1}, {"identity_check": True}),
        ({"is_appliable_by_user": False}, {"appliable": False}),
        ({"apply_start_datetime": None}, {"opens_at": None}),
    ],
)
def test_conditions_read_each_flag(api, overrides, expected):
    _mock_event(_event(**overrides))
    found = api.conditions(TOKEN, EVENT)
    for name, value in expected.items():
        assert getattr(found, name) == value


def _item(**overrides) -> dict:
    return {"id": 7, "type": 3, "title": "Deck?", "answer_list": [], "required": False, "order": 1} | overrides


@respx.mock
def test_a_real_questionnaire_is_read_with_its_questions_and_intro(api):
    _mock_event(_event(), httpx.Response(200, json=QUESTIONNAIRE))
    assert api.conditions(TOKEN, EVENT).questionnaire == Questionnaire(
        (PLAYED, NOTICED), "Thank your for applying for the event. Please answer a few questions."
    )


@respx.mock
def test_each_question_type_has_its_kind_and_questions_come_in_order(api):
    items = [
        _item(id=1, type=6, answer_list=["A", "B"], order=5, required=True),
        _item(id=2, type=2, answer_list=["X", "Y"], order=4),
        _item(id=3, type=5, order=3),
        _item(id=4, type=3, order=2),
        _item(id=5, type=4, answer_list=["Yes"], order=1),
    ]
    _mock_event(_event(), ok({"items": items}))
    found = api.conditions(TOKEN, EVENT).questionnaire
    assert [(q.id, q.kind) for q in found.questions] == [
        (5, QuestionKind.SINGLE),
        (4, QuestionKind.TEXT),
        (3, QuestionKind.NUMBER),
        (2, QuestionKind.MULTIPLE),
        (1, QuestionKind.SINGLE),
    ]
    assert found.questions[-1] == Question(1, QuestionKind.SINGLE, "Deck?", True, ("A", "B"))
    assert not found.unsupported and found.intro == ""


@respx.mock
@pytest.mark.parametrize(
    ("item", "logged"),
    [
        (_item(id=9, type=8), "question 9 has an unknown type 8"),
        (_item(id=9, sub_questions=[{"id": 10, "type": 3, "title": "Why?"}]), "question 9 has follow-up questions"),
    ],
)
def test_a_question_the_app_cant_show_leaves_the_entry_to_the_site(api, caplog, item, logged):
    _mock_event(_event(), ok({"items": [_item(id=1), item]}))
    with caplog.at_level(logging.WARNING, logger="bounty_board.adapters.tcg_plus.account"):
        found = api.conditions(TOKEN, EVENT).questionnaire
    assert found.unsupported and [q.id for q in found.questions] == [1]
    assert f"TCG+ event {EVENT}: {logged}" in caplog.text


@respx.mock
@pytest.mark.parametrize(
    "item",
    [
        {"type": 3, "title": "Deck?"},
        {"id": 7, "title": "Deck?"},
        {"id": 7, "type": 3},
        _item(id="seven"),
        _item(type=4, answer_list=[]),
        "Deck?",
    ],
)
def test_a_question_missing_its_parts_is_a_layout_error(api, item):
    _mock_event(_event(), ok({"items": [item]}))
    with pytest.raises(SiteLayoutError, match="questionnaire"):
        api.conditions(TOKEN, EVENT)


@respx.mock
def test_a_questionnaire_is_logged_with_its_event_and_size(api, caplog):
    _mock_event(_event(), httpx.Response(200, json=QUESTIONNAIRE))
    with caplog.at_level(logging.INFO, logger="bounty_board.adapters.tcg_plus.account"):
        api.conditions(TOKEN, EVENT)
    assert f"TCG+ event {EVENT} has a questionnaire (2 questions)" in caplog.text


@respx.mock
def test_an_empty_questionnaire_is_not_logged(api, caplog):
    _mock_event(_event())
    with caplog.at_level(logging.INFO, logger="bounty_board.adapters.tcg_plus.account"):
        assert api.conditions(TOKEN, EVENT).questionnaire == Questionnaire()
    assert "has a questionnaire" not in caplog.text


@respx.mock
def test_no_questionnaire_page_means_no_questionnaire(api):
    _mock_event(_event(), refused(404))
    assert api.conditions(TOKEN, EVENT).questionnaire == Questionnaire()


@respx.mock
def test_a_questionnaire_that_cant_be_read_is_a_refusal_in_words(api, caplog):
    _mock_event(_event(), refused(500, alert="serverErrorMessage"))
    with (
        caplog.at_level(logging.WARNING, logger="bounty_board.adapters.tcg_plus.account"),
        pytest.raises(RefusedError) as caught,
    ):
        api.conditions(TOKEN, EVENT)
    assert caught.value.reason() == "TCG+ had a problem on its side. Try again in a while."
    assert f"TCG+ questionnaire of event {EVENT} refused" in caplog.text


@respx.mock
def test_conditions_without_an_event_are_a_layout_error(api):
    respx.get(f"{API_BASE_URL}/user/event/{EVENT}").mock(return_value=ok({}))
    with pytest.raises(SiteLayoutError):
        api.conditions(TOKEN, EVENT)


@respx.mock
def test_an_unreadable_opening_is_a_layout_error(api):
    _mock_event(_event(apply_start_datetime="soon"))
    with pytest.raises(SiteLayoutError, match="registration opening"):
        api.conditions(TOKEN, EVENT)


# ---------------------------------------------------------------- entering


@respx.mock
def test_register_sends_what_the_site_sends(api):
    master = respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    route = respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(return_value=ok({"team_status": "applied"}))
    assert api.register(TOKEN, EVENT) == EntryResult(EntryOutcome.REGISTERED)
    assert api.register(TOKEN, EVENT).outcome is EntryOutcome.REGISTERED
    request = route.calls.last.request
    assert request.headers[AUTH_HEADER] == TOKEN
    assert json.loads(request.content) == {
        "questionnaire_items": [],
        "pref_code_for_add_points": None,
        "app_version": "2.63.1",
    }
    assert master.call_count == 1  # read once


@respx.mock
def test_register_sends_the_answers_as_the_site_does(api):
    respx.get(f"{API_BASE_URL}/masterdata").mock(
        return_value=httpx.Response(200, json={"success": {"master": {"app_version": [{"value": "2.64.1"}]}}})
    )
    route = respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(return_value=ok({"team_status": "applied"}))
    answers = [
        Answer(NOTICED, ("Official Webpage (https://en.onepiece-cardgame.com/beginners/)",)),
        Answer(PLAYED, ("Yes",)),
    ]
    assert api.register(TOKEN, EVENT, answers).outcome is EntryOutcome.REGISTERED
    assert json.loads(route.calls.last.request.content) == APPLY_ANSWERS  # sorted by question id


@respx.mock
def test_several_ticked_options_go_joined_in_the_order_ticked(api):
    respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    route = respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(return_value=ok({"team_status": "applied"}))
    decks = Question(3, QuestionKind.MULTIPLE, "Decks", True, ("Red", "Blue", "Green"))
    age = Question(12, QuestionKind.NUMBER, "Age")
    api.register(TOKEN, EVENT, [Answer(age, ("17",)), Answer(decks, ("Green", "Red"))])
    assert json.loads(route.calls.last.request.content)["questionnaire_items"] == [
        {"id": "3", "answer": "Green,Red", "title": "Decks"},
        {"id": "12", "answer": "17", "title": "Age"},
    ]


@respx.mock
def test_answers_tcg_plus_refuses_are_put_in_its_words(api):
    respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(
        return_value=refused(400, validations={"questionnaire_items": ["questionnaireRequired"]})
    )
    result = api.register(TOKEN, EVENT, [Answer(PLAYED, ("Yes",))])
    assert result.outcome is EntryOutcome.REFUSED and result.detail  # TCG+'s reason, in words


@respx.mock
def test_register_on_a_full_event_goes_on_the_waiting_list(api):
    respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(return_value=ok({"team_status": "alternate winning"}))
    assert api.register(TOKEN, EVENT).outcome is EntryOutcome.WAITLISTED


@respx.mock
def test_register_without_an_address(api):
    respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(return_value=ok({"not_registered_address": True}))
    assert api.register(TOKEN, EVENT).outcome is EntryOutcome.NEEDS_ADDRESS


@respx.mock
def test_new_terms_need_the_site(api):
    respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(
        return_value=refused(400, validations={"term_of_use": ["agreeTermOfUse"]})
    )
    assert api.register(TOKEN, EVENT).outcome is EntryOutcome.NEEDS_SITE


@respx.mock
@pytest.mark.parametrize(
    ("error", "outcome"),
    [
        ({"validations": {"event": ['EVEventAppliedUser002|{"n": 1}']}}, EntryOutcome.TIME_CLASH),
        ({"alert": "EVEventAppliedUser002"}, EntryOutcome.TIME_CLASH),
        ({"exception": [{"message": "EVEventAppliedUser001"}]}, EntryOutcome.ALREADY_ENTERED),
        ({"validations": {"event": ["EVAppliableEvent001"]}}, EntryOutcome.CLOSED),
        ({"validations": {"event": ["ECEventOnTheDayReception003"]}}, EntryOutcome.EVENT_CANCELLED),
        ({"validations": {"user": ["ESUserAgree001"]}}, EntryOutcome.NEEDS_SITE),
    ],
)
def test_codes_with_an_outcome_of_their_own_become_it(api, error, outcome):
    respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(return_value=refused(400, **error))
    assert api.register(TOKEN, EVENT) == EntryResult(outcome)


@respx.mock
@pytest.mark.parametrize(
    ("error", "detail"),
    [
        ({"alert": "penaltyUserMessage"}, "The account is suspended on TCG+ as a penalty"),
        ({"exception": [{"message": "ECEventApply011"}]}, "The event is full."),
        ({"validations": {"event": ['EVEventClass021|{"max": 32}']}}, "The capacity must be 32 or less."),
        ({"validations": {"event": ['EEEvent022|{"limit": 3}']}}, "under 3 characters"),
        ({"validations": {"event": ["EEEvent022"]}}, "under … characters"),
        ({"validations": {"event": ["EVEventClass021|not json"]}}, "The capacity must be … or less."),
        ({"validations": {"event": ["brandNewCode"]}}, "a reason the app doesn't know yet (TCG+ code brandNewCode)"),
        ({"validations": {"some_field": []}}, "(TCG+ code some_field)"),
        ({"message": "noSpacesCode"}, "(TCG+ code noSpacesCode)"),
        ({"message": "Server says no"}, "gave no reason (HTTP 409)"),
        ({"exception": [{"message": 'No routes found for "/x".'}]}, "gave no reason (HTTP 409)"),
        ({"alert": "errAlertMessage"}, "TCG+ didn't accept what the app sent for this event."),
        ({}, "gave no reason (HTTP 409)"),
    ],
)
def test_other_refusals_are_put_in_words(api, error, detail):
    respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(return_value=refused(409, **error))
    result = api.register(TOKEN, EVENT)
    assert result.outcome is EntryOutcome.REFUSED and detail in result.detail


@respx.mock
def test_two_codes_read_as_one_text_each_once(api):
    respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    error = {"validations": {"a": ["ECEventApply011", "ECEventOnTheDayReception002"], "b": ["ECEventApply025"]}}
    respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(return_value=refused(400, **error))
    detail = api.register(TOKEN, EVENT).detail
    assert detail == "The event is full. The account has reached TCG+'s limit of entries for this month."


@respx.mock
def test_tcg_plus_sentences_are_logged_never_shown(api, caplog):
    respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    error = {"exception": [{"message": 'No routes found for "/x".'}], "alert": "ECEventApply011"}
    respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(return_value=refused(400, **error))
    with caplog.at_level(logging.WARNING):
        result = api.register(TOKEN, EVENT)
    assert result == EntryResult(EntryOutcome.REFUSED, "The event is full.")
    assert 'No routes found for "/x".' in caplog.text and "has no text" not in caplog.text


@respx.mock
def test_a_cancel_tcg_plus_finds_no_entry_for_is_not_entered(api):
    _entries()
    respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(
        return_value=refused(400, validations={"event": ["EVUserCheckinCode002"]})
    )
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.NOT_ENTERED)


@respx.mock
def test_an_unknown_code_is_logged_to_be_added(api, caplog):
    respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(return_value=refused(400, alert="brandNewCode"))
    with caplog.at_level(logging.WARNING, logger="bounty_board.adapters.tcg_plus.refusals"):
        api.register(TOKEN, EVENT)
    assert "TCG+ refusal code 'brandNewCode' has no text" in caplog.text


@respx.mock
def test_master_data_without_a_version_is_a_layout_error(api):
    respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=ok({"master": {}}))
    with pytest.raises(SiteLayoutError, match="app version"):
        api.register(TOKEN, EVENT)


@respx.mock
def test_cancel_withdraws_the_entry(api):
    _entries()
    route = respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(return_value=ok({}))
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCELLED)
    assert json.loads(route.calls.last.request.content) == {"cancel_reason": CANCEL_REASON}


TOO_LATE = "The event has already begun, so the entry can't be cancelled any more."
NO_CANCEL = "This event doesn't let players cancel their own entry. Ask the store."


@respx.mock
def test_cancel_refused(api):
    _entries()
    respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(
        return_value=refused(400, validations={"event": ["EEEventCancel001"]})
    )
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.REFUSED, TOO_LATE)


NO_ROUTE = {"exception": [{"message": 'No routes found for "/api/user/x/register".'}]}


def _entries(*entries: dict) -> None:
    respx.get(f"{API_BASE_URL}/user/my/event").mock(return_value=ok({"events": list(entries), "total": len(entries)}))


@pytest.mark.regression
@respx.mock
def test_cancel_tries_the_entry_id_before_the_event_id(api):
    """The event's ID used to be tried first, before the entry list was read to check it against other entries."""
    entry = respx.delete(f"{API_BASE_URL}/user/555/register").mock(return_value=ok({}))
    event = respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(return_value=ok({}))
    _entries({"id": 555, "event_id": EVENT}, {"id": 556, "event_id": 9})
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCELLED)
    assert json.loads(entry.calls.last.request.content) == {"cancel_reason": CANCEL_REASON}
    assert not event.called


@respx.mock
def test_cancel_with_no_route_for_the_entry_id_falls_back_to_the_event_id(api):
    respx.delete(f"{API_BASE_URL}/user/555/register").mock(return_value=refused(404, **NO_ROUTE))
    event = respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(return_value=ok({}))
    _entries({"id": 555, "event_id": EVENT})
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCELLED)
    assert event.called


@respx.mock
def test_cancel_uses_the_event_id_when_the_entry_list_does_not_show_the_event(api):
    event = respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(return_value=ok({}))
    _entries({"id": 556, "event_id": 9})
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCELLED)
    assert event.call_count == 1


@pytest.mark.regression
@respx.mock
def test_cancel_never_uses_the_event_id_that_is_another_entrys_own_id(api, caplog):
    """The event's ID was sent to the withdraw route unchecked, so it could withdraw another entry with that ID."""
    deletes = respx.delete(url__regex=rf"{API_BASE_URL}/user/\d+/register").mock(return_value=ok({}))
    _entries({"id": EVENT, "event_id": 77})
    with caplog.at_level(logging.WARNING, "bounty_board.adapters.tcg_plus.account"):
        assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCEL_ON_SITE)
    assert not deletes.called
    assert any("entry ID of another entry" in r.message for r in caplog.records)


@pytest.mark.regression
@pytest.mark.parametrize(
    "listing",
    [
        httpx.Response(403, text="<html>blocked</html>"),
        httpx.Response(429, text="slow down"),
        httpx.ConnectError("down"),
        ok({"events": "nope"}),
    ],
    ids=["firewall", "rate-limit", "network", "layout"],
)
@respx.mock
def test_cancel_withdraws_by_the_event_id_when_the_entry_list_cannot_be_read(api, listing, caplog):
    """The entry list is read before every cancel; when that read failed, the cancel raised and never sent the
    withdraw by the event's ID that would have worked."""
    respx.get(f"{API_BASE_URL}/user/my/event").mock(
        side_effect=listing if isinstance(listing, Exception) else [listing] * 3
    )
    withdraw = respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(return_value=ok({}))
    with caplog.at_level(logging.WARNING, "bounty_board.adapters.tcg_plus.account"):
        assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCELLED)
    assert withdraw.call_count == 1
    assert any("entry list unreadable" in r.message and r.levelno == logging.WARNING for r in caplog.records)


@respx.mock
def test_cancel_still_reports_a_refusal_when_the_entry_list_cannot_be_read(api):
    respx.get(f"{API_BASE_URL}/user/my/event").mock(return_value=httpx.Response(403, text="blocked"))
    respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(
        return_value=refused(400, validations={"event": ["EEEventCancel001"]})
    )
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.REFUSED, TOO_LATE)


@respx.mock
def test_cancel_signed_out_while_reading_the_entry_list_is_raised(api):
    respx.get(f"{API_BASE_URL}/user/my/event").mock(return_value=httpx.Response(401))
    withdraw = respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(return_value=ok({}))
    with pytest.raises(SignedOutError):
        api.cancel(TOKEN, EVENT)
    assert not withdraw.called


@respx.mock
def test_cancel_with_no_route_for_any_id_sends_the_user_to_the_site(api):
    respx.delete(url__regex=rf"{API_BASE_URL}/user/\d+/register").mock(return_value=refused(404, **NO_ROUTE))
    _entries({"id": 555, "event_id": EVENT})
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCEL_ON_SITE)


@respx.mock
def test_cancel_with_no_entry_on_the_list_sends_the_user_to_the_site(api):
    deletes = respx.delete(url__regex=rf"{API_BASE_URL}/user/\d+/register").mock(return_value=refused(404, **NO_ROUTE))
    _entries({"id": EVENT})
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCEL_ON_SITE)
    assert deletes.call_count == 1


@respx.mock
def test_cancel_never_uses_an_entry_id_that_is_another_entered_event(api):
    deletes = respx.delete(url__regex=rf"{API_BASE_URL}/user/\d+/register").mock(return_value=refused(404, **NO_ROUTE))
    _entries({"id": 9, "event_id": EVENT}, {"id": 9})
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCEL_ON_SITE)
    assert [str(c.request.url) for c in deletes.calls] == [f"{API_BASE_URL}/user/{EVENT}/register"]


@respx.mock
def test_cancel_refused_by_the_entry_id_is_reported(api):
    respx.delete(f"{API_BASE_URL}/user/555/register").mock(
        return_value=refused(400, validations={"event": ["EEEventCancel001"]})
    )
    _entries({"id": 555, "event_id": EVENT})
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.REFUSED, TOO_LATE)


@respx.mock
def test_cancel_asks_for_the_api_version_the_withdraw_route_exists_in(api):
    _entries()
    route = respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(return_value=httpx.Response(204))
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCELLED)  # TCG+ answers a withdraw with no body
    assert route.calls.last.request.headers["X-Accept-Version"] == "v1"


@respx.mock
def test_every_call_asks_for_the_sites_api_version(api):
    route = respx.get(f"{API_BASE_URL}/user/profile").mock(return_value=ok({"player_name": "Ran"}))
    api.account(TOKEN)
    assert route.calls.last.request.headers["X-Accept-Version"] == "v1"


@respx.mock
def test_an_empty_answer_other_than_no_content_is_a_refusal(api):
    _entries()
    respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(return_value=httpx.Response(500))
    assert api.cancel(TOKEN, EVENT) == EntryResult(
        EntryOutcome.REFUSED, "TCG+ answered with an error and gave no reason (HTTP 500). Try again in a while."
    )


@respx.mock
def test_a_404_naming_a_field_is_a_refusal_not_a_missing_route(api):
    respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(
        return_value=refused(404, validations={"event": ["ECEventCancel001"]})
    )
    _entries()
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.REFUSED, NO_CANCEL)


# ---------------------------------------------------------------- entries


@respx.mock
def test_entered_reads_every_page(api):
    def page(request):
        offset = int(request.url.params["offset"])
        events = [{"id": i} for i in range(offset, min(offset + ENTRIES_PAGE, 150))]
        return ok({"events": events, "total": 150})

    route = respx.get(f"{API_BASE_URL}/user/my/event").mock(side_effect=page)
    assert api.entered(TOKEN) == set(range(150))
    assert route.call_count == 2
    assert route.calls.last.request.url.params["selected_tab"] == "1"


@respx.mock
def test_entered_prefers_event_id_over_the_entry_id(api):
    respx.get(f"{API_BASE_URL}/user/my/event").mock(
        return_value=ok({"events": [{"id": 1, "event_id": 77}, {"id": 78}, {"name": "broken"}, "odd"], "total": 4})
    )
    assert api.entered(TOKEN) == {77, 78}


@respx.mock
def test_entered_with_none(api):
    respx.get(f"{API_BASE_URL}/user/my/event").mock(return_value=ok({"events": [], "total": 0}))
    assert api.entered(TOKEN) == set()


@respx.mock
def test_entered_without_a_list_is_a_layout_error(api):
    respx.get(f"{API_BASE_URL}/user/my/event").mock(return_value=ok({"total": 0}))
    with pytest.raises(SiteLayoutError):
        api.entered(TOKEN)


# ---------------------------------------------------------------- failures


@respx.mock
def test_network_failure_is_a_source_error(api):
    respx.get(f"{API_BASE_URL}/user/register/refresh_token").mock(side_effect=httpx.ConnectError("down"))
    with pytest.raises(SourceError, match="ConnectError"):
        api.renew(TOKEN)


@respx.mock
def test_html_instead_of_json_is_a_layout_error(api):
    respx.get(f"{API_BASE_URL}/user/register/refresh_token").mock(return_value=httpx.Response(200, text="<html>"))
    with pytest.raises(SiteLayoutError, match="not JSON"):
        api.renew(TOKEN)


@pytest.mark.regression
@pytest.mark.parametrize("status", [403, 429, 500, 502, 503])
@respx.mock
def test_a_firewall_or_maintenance_page_is_unreachable_not_a_layout_change(api, caplog, status):
    """A non-JSON 403/5xx page used to be a ``SiteLayoutError`` ("TCG+ changed"), though it is the firewall or
    maintenance page: the user was told the site's layout changed."""
    respx.get(f"{API_BASE_URL}/user/register/refresh_token").mock(return_value=httpx.Response(status, text="<html>"))
    with (
        caplog.at_level(logging.WARNING, "bounty_board.adapters.tcg_plus.account"),
        pytest.raises(SourceError, match=f"HTTP {status}") as raised,
    ):
        api.renew(TOKEN)
    assert not isinstance(raised.value, SiteLayoutError)
    assert any(r.levelno == logging.WARNING and "firewall" in r.message for r in caplog.records)


@respx.mock
def test_html_with_another_error_status_is_still_a_layout_error(api):
    respx.get(f"{API_BASE_URL}/user/register/refresh_token").mock(return_value=httpx.Response(418, text="<html>"))
    with pytest.raises(SiteLayoutError, match="HTTP 418"):
        api.renew(TOKEN)


@pytest.mark.regression
@pytest.mark.parametrize("body", ["null", "7", '"text"', "[1]"])
@respx.mock
def test_an_answer_that_is_not_an_object_is_not_a_crash(api, body):
    """``"success" not in body`` raised ``TypeError`` for a ``null`` or number body."""
    respx.get(f"{API_BASE_URL}/user/register/refresh_token").mock(return_value=httpx.Response(200, text=body))
    with pytest.raises(SiteLayoutError, match="unexpected answer"):
        api.renew(TOKEN)


@pytest.mark.regression
@pytest.mark.parametrize("body", ["null", "7", '"text"', "[1]"])
@respx.mock
def test_an_error_status_with_a_body_that_is_not_an_object_is_a_refusal(api, body):
    """Same crash on error statuses: ``null`` or a number as the body of a 400."""
    respx.get(f"{API_BASE_URL}/user/register/refresh_token").mock(return_value=httpx.Response(400, text=body))
    with pytest.raises(RefusedError):
        api.renew(TOKEN)


# ---------------------------------------------------------------- retries


@pytest.mark.regression
@respx.mock
def test_a_read_that_failed_for_a_moment_is_tried_again(api, pauses):
    """Every call was single-shot: one dropped connection or 503 failed a whole check."""
    route = respx.get(f"{API_BASE_URL}/user/profile").mock(
        side_effect=[httpx.ConnectError("down"), httpx.Response(503), ok({"player_name": "Ana"})]
    )
    assert api.account(TOKEN).player_name == "Ana"
    assert route.call_count == 3 and len(pauses) == 2


@pytest.mark.regression
@respx.mock
def test_a_write_is_never_sent_twice(api):
    """A write that failed after reaching TCG+ may have happened: sending it again could enter a player twice."""
    respx.get(f"{API_BASE_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    route = respx.post(f"{API_BASE_URL}/user/event/apply/{EVENT}").mock(side_effect=httpx.ReadTimeout("slow"))
    with pytest.raises(SourceError):
        api.register(TOKEN, EVENT)
    assert route.call_count == 1


@pytest.mark.regression
@respx.mock
def test_a_withdraw_is_never_sent_twice(api):
    _entries()
    route = respx.delete(f"{API_BASE_URL}/user/{EVENT}/register").mock(return_value=httpx.Response(503, text="<html>"))
    with pytest.raises(SourceError):
        api.cancel(TOKEN, EVENT)
    assert route.call_count == 1


@respx.mock
def test_success_that_isnt_an_object_is_a_layout_error(api):
    respx.get(f"{API_BASE_URL}/user/register/refresh_token").mock(
        return_value=httpx.Response(200, json={"success": []})
    )
    with pytest.raises(SiteLayoutError):
        api.renew(TOKEN)


@respx.mock
def test_tokens_never_reach_the_log(api, caplog):
    caplog.set_level("DEBUG")
    respx.get(f"{API_BASE_URL}/user/register/refresh_token").mock(return_value=refused(500))
    with pytest.raises(SourceError):
        api.renew(TOKEN)
    assert TOKEN not in caplog.text


@respx.mock
def test_entered_stops_after_the_page_limit_and_says_so(api, caplog):
    def page(request):
        offset = int(request.url.params["offset"])
        return ok({"events": [{"id": offset + i} for i in range(ENTRIES_PAGE)], "total": 100_000})

    route = respx.get(f"{API_BASE_URL}/user/my/event").mock(side_effect=page)
    with caplog.at_level(logging.WARNING, "bounty_board.adapters.tcg_plus.account"):
        entered = api.entered(TOKEN)
    assert route.call_count == MAX_ENTRY_PAGES and len(entered) == MAX_ENTRY_PAGES * ENTRIES_PAGE
    assert "more than" in caplog.text


@respx.mock
def test_a_renewal_without_a_token_is_a_layout_error(api):
    respx.get(f"{API_BASE_URL}/user/register/refresh_token").mock(return_value=ok({}))
    with pytest.raises(SiteLayoutError, match="no user_token"):
        api.renew(TOKEN)


# ---------------------------------------------------------------- TCG+'s clock


@respx.mock
def test_the_server_clock_comes_from_the_last_answer_date_header(api):
    respx.get(f"{API_BASE_URL}/user/profile").mock(
        return_value=httpx.Response(
            200, json={"success": {"player_name": "Ana"}}, headers={"Date": "Sat, 21 Nov 2026 09:00:05 GMT"}
        )
    )
    assert api.server_clock() is None  # no answer yet on this thread
    before = dt.datetime.now(dt.UTC)
    api.account("token")
    server, received = api.server_clock()
    assert server == dt.datetime(2026, 11, 21, 9, 0, 5, tzinfo=dt.UTC)
    assert before <= received <= dt.datetime.now(dt.UTC)


@respx.mock
@pytest.mark.parametrize("headers", [{}, {"Date": "not a date"}])
def test_no_readable_date_gives_no_server_clock(api, headers):
    respx.get(f"{API_BASE_URL}/user/profile").mock(
        return_value=httpx.Response(200, json={"success": {"player_name": "Ana"}}, headers=headers)
    )
    api.account("token")
    assert api.server_clock() is None


@respx.mock
def test_each_thread_reads_its_own_answer_clock(api):
    import threading

    respx.get(f"{API_BASE_URL}/user/profile").mock(
        return_value=httpx.Response(
            200, json={"success": {"player_name": "Ana"}}, headers={"Date": "Sat, 21 Nov 2026 09:00:05 GMT"}
        )
    )
    api.account("token")
    seen = []
    other = threading.Thread(target=lambda: seen.append(api.server_clock()))
    other.start()
    other.join(5)
    assert seen == [None] and api.server_clock() is not None
