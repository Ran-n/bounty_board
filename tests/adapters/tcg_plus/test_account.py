#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.845641
Revised: 2026/10/27 16:38:16.007044

TCG+ account adapter against the API (mocked with respx): signing in,
renewing the session, entry conditions, entering, withdrawing and the list
of entries, with every refusal turned into an outcome or an error.
"""

import base64
import datetime as dt
import json
import logging

import httpx
import pytest
import respx

from bounty_board.adapters.tcg_plus.account import (
    API_URL,
    AUTH_HEADER,
    CANCEL_REASON,
    ENTRIES_PAGE,
    TcgPlusAccounts,
    account_id,
)
from bounty_board.application.ports.site import SiteLayoutError, SourceError
from bounty_board.application.ports.store_entries import SignedOutError
from bounty_board.domain.store_entries import EntryConditions, EntryOutcome, EntryResult, TcgPlusAccount

TOKEN = "jwt-abc"
EVENT = 8164001
MASTER = {"success": {"master": {"app_version": [{"logical_name": "app", "value": "2.63.1", "sort_order": 1}]}}}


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
    respx.get(f"{API_URL}/user/event/{EVENT}").mock(return_value=ok({"event": event}))
    respx.get(f"{API_URL}/user/event/{EVENT}/before_application_questionnaire").mock(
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
    route = respx.get(f"{API_URL}/user/profile").mock(return_value=ok({"player_name": "Ana"}))
    assert api.account(token) == TcgPlusAccount("Ana", "42")
    assert route.calls.last.request.headers[AUTH_HEADER] == token


@pytest.mark.parametrize("token", ["opaque", "a.!!!.c", jwt({"user": 1}), jwt({"bnid": "x"}), "a." + "e30" + ".c"])
def test_a_token_naming_no_account_gives_no_id(token, caplog):
    assert account_id(token) == ""
    assert "names no account" in caplog.text


@respx.mock
def test_renew_returns_the_fresh_token(api):
    route = respx.get(f"{API_URL}/user/register/refresh_token").mock(return_value=ok({"user_token": "jwt-new"}))
    assert api.renew(TOKEN) == "jwt-new"
    assert route.calls.last.request.headers[AUTH_HEADER] == TOKEN


@respx.mock
def test_401_means_signed_out(api):
    respx.get(f"{API_URL}/user/register/refresh_token").mock(return_value=refused(401))
    with pytest.raises(SignedOutError):
        api.renew(TOKEN)


@respx.mock
def test_account_finds_the_player_name_wherever_the_profile_keeps_it(api):
    respx.get(f"{API_URL}/user/profile").mock(return_value=ok({"profile": {"player": {"player_name": "Ran"}}}))
    assert api.account(TOKEN) == TcgPlusAccount("Ran")


@respx.mock
def test_account_without_a_name(api):
    respx.get(f"{API_URL}/user/profile").mock(return_value=ok({"profile": [{"other": 1}]}))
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


@respx.mock
def test_a_questionnaire_with_items_needs_the_site(api):
    _mock_event(_event(), ok({"items": [{"question": "Deck?"}]}))
    assert api.conditions(TOKEN, EVENT).questionnaire is True


@respx.mock
def test_a_questionnaire_is_logged_with_its_event_and_size(api, caplog):
    _mock_event(_event(), ok({"items": [{"question": "Deck?"}, {"question": "Leader?"}]}))
    with caplog.at_level(logging.INFO, logger="bounty_board.adapters.tcg_plus.account"):
        api.conditions(TOKEN, EVENT)
    assert f"TCG+ event {EVENT} has a questionnaire (2 questions)" in caplog.text


@respx.mock
def test_an_empty_questionnaire_is_not_logged(api, caplog):
    _mock_event(_event())
    with caplog.at_level(logging.INFO, logger="bounty_board.adapters.tcg_plus.account"):
        assert api.conditions(TOKEN, EVENT).questionnaire is False
    assert "has a questionnaire" not in caplog.text


@respx.mock
def test_no_questionnaire_page_means_no_questionnaire(api):
    _mock_event(_event(), refused(404))
    assert api.conditions(TOKEN, EVENT).questionnaire is False


@respx.mock
def test_a_questionnaire_that_cant_be_read_is_an_error(api):
    _mock_event(_event(), refused(500, message="boom"))
    with pytest.raises(SourceError, match="questionnaire"):
        api.conditions(TOKEN, EVENT)


@respx.mock
def test_conditions_without_an_event_are_a_layout_error(api):
    respx.get(f"{API_URL}/user/event/{EVENT}").mock(return_value=ok({}))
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
    master = respx.get(f"{API_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    route = respx.post(f"{API_URL}/user/event/apply/{EVENT}").mock(return_value=ok({"team_status": "applied"}))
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
def test_register_on_a_full_event_goes_on_the_waiting_list(api):
    respx.get(f"{API_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    respx.post(f"{API_URL}/user/event/apply/{EVENT}").mock(return_value=ok({"team_status": "alternate winning"}))
    assert api.register(TOKEN, EVENT).outcome is EntryOutcome.WAITLISTED


@respx.mock
def test_register_without_an_address(api):
    respx.get(f"{API_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    respx.post(f"{API_URL}/user/event/apply/{EVENT}").mock(return_value=ok({"not_registered_address": True}))
    assert api.register(TOKEN, EVENT).outcome is EntryOutcome.NEEDS_ADDRESS


@respx.mock
def test_new_terms_need_the_site(api):
    respx.get(f"{API_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    respx.post(f"{API_URL}/user/event/apply/{EVENT}").mock(
        return_value=refused(400, validations={"term_of_use": ["agreeTermOfUse"]})
    )
    assert api.register(TOKEN, EVENT).outcome is EntryOutcome.NEEDS_SITE


@respx.mock
@pytest.mark.parametrize(
    ("error", "detail"),
    [
        (
            {"validations": {"event": ['alreadyApplied|{"n": 1}', "overMaxJoinCount"]}},
            "already applied; over max join count",
        ),
        ({"validations": {"judge_user_participation": "judgeUser"}}, "judge user"),
        ({"alert": "penaltyUserMessage"}, "penalty user message"),
        ({"exception": [{"message": "penaltyUser"}]}, "penalty user"),
        ({"validations": {"some_field": []}}, "some field"),
        ({"message": "Server says no"}, "Server says no"),
        ({}, "HTTP 409"),
    ],
)
def test_other_refusals_are_put_in_words(api, error, detail):
    respx.get(f"{API_URL}/masterdata").mock(return_value=httpx.Response(200, json=MASTER))
    respx.post(f"{API_URL}/user/event/apply/{EVENT}").mock(return_value=refused(409, **error))
    assert api.register(TOKEN, EVENT) == EntryResult(EntryOutcome.REFUSED, detail)


@respx.mock
def test_master_data_without_a_version_is_a_layout_error(api):
    respx.get(f"{API_URL}/masterdata").mock(return_value=ok({"master": {}}))
    with pytest.raises(SiteLayoutError, match="app version"):
        api.register(TOKEN, EVENT)


@respx.mock
def test_cancel_withdraws_the_entry(api):
    route = respx.delete(f"{API_URL}/user/{EVENT}/register").mock(return_value=ok({}))
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCELLED)
    assert json.loads(route.calls.last.request.content) == {"cancel_reason": CANCEL_REASON}


@respx.mock
def test_cancel_refused(api):
    respx.delete(f"{API_URL}/user/{EVENT}/register").mock(
        return_value=refused(400, validations={"event": ["notCancelable"]})
    )
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.REFUSED, "not cancelable")


NO_ROUTE = {"exception": [{"message": 'No routes found for "/api/user/x/register".'}]}


def _entries(*entries: dict) -> None:
    respx.get(f"{API_URL}/user/my/event").mock(return_value=ok({"events": list(entries), "total": len(entries)}))


@respx.mock
def test_cancel_does_not_read_the_entry_list_when_the_event_id_works(api):
    respx.delete(f"{API_URL}/user/{EVENT}/register").mock(return_value=ok({}))
    entries = respx.get(f"{API_URL}/user/my/event")
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCELLED)
    assert not entries.called


@respx.mock
def test_cancel_with_no_route_for_the_event_tries_its_entry_id(api):
    respx.delete(f"{API_URL}/user/{EVENT}/register").mock(return_value=refused(404, **NO_ROUTE))
    entry = respx.delete(f"{API_URL}/user/555/register").mock(return_value=ok({}))
    _entries({"id": 555, "event_id": EVENT}, {"id": 556, "event_id": 9})
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCELLED)
    assert json.loads(entry.calls.last.request.content) == {"cancel_reason": CANCEL_REASON}


@respx.mock
def test_cancel_with_no_route_for_any_id_sends_the_user_to_the_site(api):
    respx.delete(url__regex=rf"{API_URL}/user/\d+/register").mock(return_value=refused(404, **NO_ROUTE))
    _entries({"id": 555, "event_id": EVENT})
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCEL_ON_SITE)


@respx.mock
def test_cancel_with_no_entry_on_the_list_sends_the_user_to_the_site(api):
    deletes = respx.delete(url__regex=rf"{API_URL}/user/\d+/register").mock(return_value=refused(404, **NO_ROUTE))
    _entries({"id": EVENT})
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCEL_ON_SITE)
    assert deletes.call_count == 1


@respx.mock
def test_cancel_never_uses_an_entry_id_that_is_another_entered_event(api):
    deletes = respx.delete(url__regex=rf"{API_URL}/user/\d+/register").mock(return_value=refused(404, **NO_ROUTE))
    _entries({"id": 9, "event_id": EVENT}, {"id": 9})
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCEL_ON_SITE)
    assert [str(c.request.url) for c in deletes.calls] == [f"{API_URL}/user/{EVENT}/register"]


@respx.mock
def test_cancel_refused_by_the_entry_id_is_reported(api):
    respx.delete(f"{API_URL}/user/{EVENT}/register").mock(return_value=refused(404, **NO_ROUTE))
    respx.delete(f"{API_URL}/user/555/register").mock(
        return_value=refused(400, validations={"event": ["notCancelable"]})
    )
    _entries({"id": 555, "event_id": EVENT})
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.REFUSED, "not cancelable")


@respx.mock
def test_cancel_asks_for_the_api_version_the_withdraw_route_exists_in(api):
    route = respx.delete(f"{API_URL}/user/{EVENT}/register").mock(return_value=httpx.Response(204))
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.CANCELLED)  # TCG+ answers a withdraw with no body
    assert route.calls.last.request.headers["X-Accept-Version"] == "v1"


@respx.mock
def test_every_call_asks_for_the_sites_api_version(api):
    route = respx.get(f"{API_URL}/user/profile").mock(return_value=ok({"player_name": "Ran"}))
    api.account(TOKEN)
    assert route.calls.last.request.headers["X-Accept-Version"] == "v1"


@respx.mock
def test_an_empty_answer_other_than_no_content_is_a_refusal(api):
    respx.delete(f"{API_URL}/user/{EVENT}/register").mock(return_value=httpx.Response(500))
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.REFUSED, "HTTP 500")


@respx.mock
def test_a_404_naming_a_field_is_a_refusal_not_a_missing_route(api):
    respx.delete(f"{API_URL}/user/{EVENT}/register").mock(
        return_value=refused(404, validations={"event": ["notFound"]})
    )
    entries = respx.get(f"{API_URL}/user/my/event")
    assert api.cancel(TOKEN, EVENT) == EntryResult(EntryOutcome.REFUSED, "not found")
    assert not entries.called


# ---------------------------------------------------------------- entries


@respx.mock
def test_entered_reads_every_page(api):
    def page(request):
        offset = int(request.url.params["offset"])
        events = [{"id": i} for i in range(offset, min(offset + ENTRIES_PAGE, 150))]
        return ok({"events": events, "total": 150})

    route = respx.get(f"{API_URL}/user/my/event").mock(side_effect=page)
    assert api.entered(TOKEN) == set(range(150))
    assert route.call_count == 2
    assert route.calls.last.request.url.params["selected_tab"] == "1"


@respx.mock
def test_entered_prefers_event_id_over_the_entry_id(api):
    respx.get(f"{API_URL}/user/my/event").mock(
        return_value=ok({"events": [{"id": 1, "event_id": 77}, {"id": 78}, {"name": "broken"}, "odd"], "total": 4})
    )
    assert api.entered(TOKEN) == {77, 78}


@respx.mock
def test_entered_with_none(api):
    respx.get(f"{API_URL}/user/my/event").mock(return_value=ok({"events": [], "total": 0}))
    assert api.entered(TOKEN) == set()


@respx.mock
def test_entered_without_a_list_is_a_layout_error(api):
    respx.get(f"{API_URL}/user/my/event").mock(return_value=ok({"total": 0}))
    with pytest.raises(SiteLayoutError):
        api.entered(TOKEN)


# ---------------------------------------------------------------- failures


@respx.mock
def test_network_failure_is_a_source_error(api):
    respx.get(f"{API_URL}/user/register/refresh_token").mock(side_effect=httpx.ConnectError("down"))
    with pytest.raises(SourceError, match="ConnectError"):
        api.renew(TOKEN)


@respx.mock
def test_html_instead_of_json_is_a_layout_error(api):
    respx.get(f"{API_URL}/user/register/refresh_token").mock(return_value=httpx.Response(403, text="<html>"))
    with pytest.raises(SiteLayoutError, match="HTTP 403"):
        api.renew(TOKEN)


@respx.mock
def test_success_that_isnt_an_object_is_a_layout_error(api):
    respx.get(f"{API_URL}/user/register/refresh_token").mock(return_value=httpx.Response(200, json={"success": []}))
    with pytest.raises(SiteLayoutError):
        api.renew(TOKEN)


@respx.mock
def test_tokens_never_reach_the_log(api, caplog):
    caplog.set_level("DEBUG")
    respx.get(f"{API_URL}/user/register/refresh_token").mock(return_value=refused(500))
    with pytest.raises(SourceError):
        api.renew(TOKEN)
    assert TOKEN not in caplog.text
