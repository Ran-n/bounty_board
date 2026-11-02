#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 12:51:49.321466
Revised: 2026/11/02 08:41:06.679312

Bandai TCG+ event page adapter: reading one event's page and the format
names from the master data (both mocked with respx), and the parser on a
real answer.
"""

import datetime as dt
import json
import logging
import threading

import httpx
import pytest
import respx
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.adapters.official_site.client import FetchError, SiteClient
from bounty_board.adapters.tcg_plus import details
from bounty_board.adapters.tcg_plus.details import (
    EVENT_URL,
    MASTER_URL,
    TcgPlusEventDetails,
    _paragraphs,
    parse_event_details,
    parse_format_names,
)
from bounty_board.adapters.tcg_plus.parser import key_words, whole_number
from bounty_board.application.ports.site import SiteLayoutError
from bounty_board.domain.store_event_details import EventStatus, LoggedChange


@pytest.fixture
def event_page(fixture_html):
    return json.loads(fixture_html("tcg_plus_event.json"))


@pytest.fixture
def master(fixture_html):
    return json.loads(fixture_html("tcg_plus_masterdata.json"))


@pytest.fixture
def tcg():
    with httpx.Client() as client:
        yield TcgPlusEventDetails(SiteClient(client))


def _names(ids):
    return tuple(f"format {i}" for i in ids)


def _body(**event):
    return {"event": {"id": 5} | event}


def test_reads_a_real_event_page(event_page):
    d = parse_event_details(event_page["success"], _names)
    assert d.event_id == 101
    assert d.status is EventStatus.ACCEPTING
    assert (d.applicants, d.capacity, d.full, d.lottery) == (7, 16, False, False)
    assert d.places_left == 9
    assert d.registration_opens_at == dt.datetime(2026, 8, 17, 19, tzinfo=dt.UTC)
    assert d.registration_closes_at == dt.datetime(2026, 10, 19, 15, tzinfo=dt.UTC)
    assert d.formats == ("format 226",)
    assert d.team_size == 1
    assert d.conditions.startswith("Themed Battle format (Players can only use 'Four Emperors'")
    assert d.notes == "Doors open at 17:00.\n\nBring sleeves."
    assert d.description.startswith("For more information, please refer to the official website.\n")
    assert d.phone == "986 000 000"
    assert d.banner_url == "https://files.test/banner.png"
    assert not d.identity_check and not d.at_store_only
    assert d.changes == (
        LoggedChange(
            dt.datetime(2026, 9, 30, 15, 35, 53, tzinfo=dt.UTC),
            "starts_at",
            "2026/10/24 10:30:00",
            "2026/10/21 18:30:00",
        ),
        LoggedChange(dt.datetime(2026, 9, 30, 15, 35, 53, tzinfo=dt.UTC), "place name", "Old hall", "New hall"),
    )
    assert d.read_at is None


def test_reads_format_names_from_the_master_data(master):
    names = parse_format_names(master["success"])
    assert names[226] == "Constructed : Standard Regulation"
    assert names[10] == "Deck Limited"


@pytest.mark.parametrize("bad", [{}, {"game_format": []}])
def test_master_data_without_formats_is_a_layout_error(bad):
    with pytest.raises(SiteLayoutError, match="no game formats"):
        parse_format_names(bad)


def test_master_data_skips_formats_without_an_id_or_name():
    raw = {"game_format": {"1": {"id": 1, "format_name": "A"}, "2": {"format_name": "B"}, "3": {"id": 3}, "4": "x"}}
    assert parse_format_names(raw) == {1: "A"}


@pytest.mark.parametrize(
    ("event", "status"),
    [
        ({"status_id": 11}, EventStatus.ACCEPTING),
        ({"status_id": "21"}, EventStatus.CLOSED),
        ({"status_id": 31}, EventStatus.DRAWN),
        ({"status_id": 51}, EventStatus.RUNNING),
        ({"status_id": 61}, EventStatus.FINISHED),
        ({"status_id": 99}, EventStatus.UNKNOWN),
        ({}, EventStatus.UNKNOWN),
    ],
)
def test_status_ids(event, status):
    assert parse_event_details(_body(**event), _names).status is status


def test_hidden_capacity_and_lottery():
    d = parse_event_details(
        _body(max_join_count=16, is_capacity_hidden=True, is_arriving_first=False, is_over_max_join_count=True), _names
    )
    assert d.capacity is None and d.lottery and d.full
    assert d.places_left is None


def test_teams_identity_checks_and_store_only_entry():
    d = parse_event_details(_body(team_count="3", is_mynumber_auth_checkin=True, no_use_tcg_plus=True), _names)
    assert d.team_size == 3 and d.identity_check and d.at_store_only


@pytest.mark.parametrize(
    "flag",
    [
        "is_mynumber_auth_entry",
        "is_mynumber_auth_checkin",
        "event_application_face_recognition_setting",
        "checkin_face_recognition_setting",
    ],
)
def test_each_identity_flag_counts(flag):
    assert parse_event_details(_body(**{flag: 1}), _names).identity_check


def test_bare_event_gets_defaults():
    d = parse_event_details(_body(), _names)
    assert (d.applicants, d.capacity, d.team_size, d.formats, d.changes) == (0, None, 1, (), ())
    assert d.notes == d.conditions == d.description == d.phone == d.banner_url == ""


def test_formats_skip_unreadable_ids():
    asked = []
    parse_event_details(_body(game_format_ids=[226, "x", None, "227"]), lambda ids: asked.append(ids) or ())
    assert asked == [[226, 227]]


@pytest.mark.parametrize("body", [{}, {"event": None}, {"event": []}])
def test_no_event_is_a_layout_error(body):
    with pytest.raises(SiteLayoutError, match="no event"):
        parse_event_details(body, _names)


@pytest.mark.parametrize("event", [{"id": "x"}, {}, {"id": 5, "apply_start_datetime": "not a date"}])
def test_unreadable_event_is_a_layout_error(event):
    with pytest.raises(SiteLayoutError, match="unreadable event"):
        parse_event_details({"event": event}, _names)


def test_change_log_known_and_unknown_items_oldest_first():
    log = [
        {"updated_at": "2026-10-02T10:00:00+00:00", "value": [{"item_name": "maxJoinCount", "old_value": 16}]},
        {"updated_at": "2026-10-01T10:00:00+00:00", "value": [{"item_name": "applyEndDatetime", "new_value": "x"}]},
        {"updated_at": "2026-10-03T10:00:00+00:00", "value": [{"item_name": "event_title", "old_value": "a"}]},
    ]
    d = parse_event_details({**_body(), "event_change_log": log}, _names)
    assert [(c.field, c.old, c.new) for c in d.changes] == [
        ("registration_closes_at", "", "x"),
        ("capacity", "16", ""),
        ("event title", "a", ""),
    ]


def test_unreadable_change_log_entry_is_skipped_with_a_warning(caplog):
    log = [
        {"value": []},
        {"updated_at": "bad", "value": []},
        {"updated_at": "2026-10-01T10:00:00+00:00", "value": [{"old_value": "no name"}]},
        {"updated_at": "2026-10-01T10:00:00+00:00", "value": [{"item_name": "endDate", "new_value": "2026-10-21"}]},
    ]
    with caplog.at_level(logging.WARNING, "bounty_board.adapters.tcg_plus.details"):
        d = parse_event_details({**_body(), "event_change_log": log}, _names)
    assert [c.field for c in d.changes] == ["end_date"]
    assert sum("unreadable TCG+ change log entry" in r.message for r in caplog.records) == 3


@pytest.mark.regression
@pytest.mark.parametrize("stamp", [None, ""])
def test_change_log_entry_without_a_time_is_skipped(stamp, caplog):
    """An entry with an empty ``updated_at`` used to become a change at ``None``, and sorting it next to a dated
    one raised TypeError, losing the whole event page."""
    log = [
        {"updated_at": stamp, "value": [{"item_name": "maxJoinCount", "old_value": 16}]},
        {"updated_at": "2026-10-01T10:00:00+00:00", "value": [{"item_name": "endDate", "new_value": "2026-10-21"}]},
    ]
    with caplog.at_level(logging.WARNING, "bounty_board.adapters.tcg_plus.details"):
        d = parse_event_details({**_body(), "event_change_log": log}, _names)
    assert [c.field for c in d.changes] == ["end_date"]
    assert any("unreadable TCG+ change log entry" in r.message for r in caplog.records)


def test_change_log_that_is_not_a_list_is_ignored():
    assert parse_event_details({**_body(), "event_change_log": {"x": 1}}, _names).changes == ()


@respx.mock
def test_fetches_the_event_and_names_its_formats_once(tcg, event_page, master):
    page = respx.get(EVENT_URL.format(101)).mock(return_value=httpx.Response(200, json=event_page))
    data = respx.get(MASTER_URL).mock(return_value=httpx.Response(200, json=master))
    first = tcg.details(101)
    second = tcg.details(101)
    assert first.formats == second.formats == ("Constructed : Standard Regulation",)
    assert page.call_count == 2 and data.call_count == 1


@respx.mock
def test_master_data_is_read_again_for_an_unknown_format(tcg, event_page, master, caplog):
    respx.get(EVENT_URL.format(101)).mock(return_value=httpx.Response(200, json=event_page))
    data = respx.get(MASTER_URL).mock(return_value=httpx.Response(200, json=master))
    tcg.details(101)
    event_page["success"]["event"]["game_format_ids"] = [226, 999]
    respx.get(EVENT_URL.format(101)).mock(return_value=httpx.Response(200, json=event_page))
    with caplog.at_level(logging.WARNING, "bounty_board.adapters.tcg_plus.details"):
        assert tcg.details(101).formats == ("Constructed : Standard Regulation",)
    assert data.call_count == 2
    assert any("formats [999] have no name" in r.message for r in caplog.records)


@pytest.mark.regression
@respx.mock
def test_a_format_the_master_data_has_no_name_for_is_not_read_again(tcg, event_page, master):
    """A format ID missing from the master data used to read the master data again on every event opened."""
    event_page["success"]["event"]["game_format_ids"] = [226, 999]
    respx.get(EVENT_URL.format(101)).mock(return_value=httpx.Response(200, json=event_page))
    data = respx.get(MASTER_URL).mock(return_value=httpx.Response(200, json=master))
    for _ in range(3):
        assert tcg.details(101).formats == ("Constructed : Standard Regulation",)
    assert data.call_count == 1


@pytest.mark.regression
@respx.mock
def test_formats_without_a_name_stay_known_when_another_turns_up(tcg, event_page, master):
    """A second unnamed format used to forget the first, so events with the first read the master data again."""
    data = respx.get(MASTER_URL).mock(return_value=httpx.Response(200, json=master))
    for ids in ([226, 998], [226, 999], [226, 998], [226, 999]):
        event_page["success"]["event"]["game_format_ids"] = ids
        respx.get(EVENT_URL.format(101)).mock(return_value=httpx.Response(200, json=event_page))
        assert tcg.details(101).formats == ("Constructed : Standard Regulation",)
    assert data.call_count == 2


@pytest.mark.regression
@respx.mock
def test_failed_master_data_is_not_asked_again_at_once(tcg, event_page, caplog, monkeypatch):
    """A failed read left nothing remembered, so every detail page asked /masterdata again, holding the lock for up
    to 30 s each time."""
    clock = [1000.0]
    monkeypatch.setattr(details.time, "monotonic", lambda: clock[0])
    respx.get(EVENT_URL.format(101)).mock(return_value=httpx.Response(200, json=event_page))
    data = respx.get(MASTER_URL).mock(return_value=httpx.Response(500))
    with caplog.at_level(logging.WARNING, "bounty_board.adapters.tcg_plus.details"):
        for _ in range(3):
            assert tcg.details(101).formats == ()
            clock[0] += 10
    assert data.call_count == 1
    assert sum("format names unreadable" in r.message for r in caplog.records) == 1


MASTER_TEXT = json.dumps({"success": {"game_format": {"226": {"id": 226, "format_name": "Standard"}}}})


class _GatedMaster:
    """A ``SiteClient`` stand-in whose master data read waits for ``release`` (``started`` says it began)."""

    def __init__(self, error: Exception | None = None) -> None:
        self.started = threading.Event()
        self.release = threading.Event()
        self.error = error
        self.reads = 0

    def fetch(self, url: str) -> str:
        self.reads += 1
        self.started.set()
        assert self.release.wait(5), "the test never released the read"
        if self.error is not None:
            raise self.error
        return MASTER_TEXT


def _in_thread(call, results: list) -> threading.Thread:
    thread = threading.Thread(target=lambda: results.append(call()), daemon=True)
    thread.start()
    return thread


@pytest.mark.regression
def test_a_slow_master_read_does_not_hold_up_a_page_whose_formats_are_known():
    """The master data was read while holding the lock, so every other details() call queued behind a read that
    is retried and can take ~3 x the timeout."""
    client = _GatedMaster()
    tcg = TcgPlusEventDetails(client)
    tcg._formats = {10: "Known"}
    first: list = []
    reader = _in_thread(lambda: tcg._format_names([226]), first)
    assert client.started.wait(5)
    assert tcg._format_names([10]) == ("Known",)  # returns while the read is still waiting
    assert not first
    client.release.set()
    reader.join(5)
    assert first == [("Standard",)]


@pytest.mark.regression
def test_callers_needing_the_master_data_share_one_read():
    client = _GatedMaster()
    tcg = TcgPlusEventDetails(client)
    results: list = []
    threads = [_in_thread(lambda: tcg._format_names([226]), results)]
    assert client.started.wait(5)
    threads += [_in_thread(lambda: tcg._format_names([226]), results) for _ in range(4)]
    client.release.set()
    for thread in threads:
        thread.join(5)
    assert results == [("Standard",)] * 5
    assert client.reads == 1


def test_a_waiting_caller_does_not_read_again_after_the_read_failed(caplog):
    client = _GatedMaster(FetchError("down"))
    tcg = TcgPlusEventDetails(client)
    results: list = []
    threads = [_in_thread(lambda: tcg._format_names([226]), results)]
    assert client.started.wait(5)
    threads.append(_in_thread(lambda: tcg._format_names([226]), results))
    with caplog.at_level(logging.WARNING, "bounty_board.adapters.tcg_plus.details"):
        client.release.set()
        for thread in threads:
            thread.join(5)
    assert results == [(), ()]
    assert client.reads == 1  # the back-off applies to the waiter too
    assert sum("format names unreadable" in r.message for r in caplog.records) == 1


def test_a_waiting_caller_reads_for_its_own_unknown_format():
    client = _GatedMaster()
    tcg = TcgPlusEventDetails(client)
    results: list = []
    threads = [_in_thread(lambda: tcg._format_names([226]), results)]
    assert client.started.wait(5)
    threads.append(_in_thread(lambda: tcg._format_names([999]), results))
    client.release.set()
    for thread in threads:
        thread.join(5)
    assert sorted(results) == [(), ("Standard",)]
    assert client.reads == 2  # 999 was not among what the first read asked about


def test_a_read_that_breaks_on_a_bug_lets_the_waiting_ones_go():
    client = _GatedMaster(RuntimeError("bug"))
    tcg = TcgPlusEventDetails(client)
    client.release.set()
    with pytest.raises(RuntimeError):
        tcg._format_names([226])
    assert tcg._reading is None
    client.error = None
    assert tcg._format_names([226]) == ("Standard",)


@respx.mock
def test_master_data_is_read_again_after_the_back_off(tcg, event_page, master, monkeypatch):
    clock = [1000.0]
    monkeypatch.setattr(details.time, "monotonic", lambda: clock[0])
    respx.get(EVENT_URL.format(101)).mock(return_value=httpx.Response(200, json=event_page))
    data = respx.get(MASTER_URL).mock(side_effect=[httpx.Response(500), httpx.Response(200, json=master)])
    assert tcg.details(101).formats == ()
    clock[0] += details.MASTER_RETRY_S + 1
    assert tcg.details(101).formats == ("Constructed : Standard Regulation",)
    assert data.call_count == 2


@respx.mock
def test_unreadable_master_data_leaves_formats_out_with_a_warning(tcg, event_page, caplog):
    respx.get(EVENT_URL.format(101)).mock(return_value=httpx.Response(200, json=event_page))
    respx.get(MASTER_URL).mock(return_value=httpx.Response(500))
    with caplog.at_level(logging.WARNING, "bounty_board.adapters.tcg_plus.details"):
        d = tcg.details(101)
    assert d.formats == () and d.applicants == 7
    assert any("format names unreadable" in r.message for r in caplog.records)


@respx.mock
def test_missing_event_is_a_fetch_error(tcg):
    respx.get(EVENT_URL.format(5)).mock(return_value=httpx.Response(404, json={"error": {"code": 404}}))
    with pytest.raises(FetchError):
        tcg.details(5)


@pytest.mark.parametrize("text", ["not json", "[]", '{"error": {}}', '{"success": []}'])
@respx.mock
def test_unexpected_answer_is_a_layout_error(tcg, text):
    respx.get(EVENT_URL.format(5)).mock(return_value=httpx.Response(200, text=text))
    with pytest.raises(SiteLayoutError, match="TCG\\+ event 5"):
        tcg.details(5)


@pytest.mark.parametrize(
    ("raw", "text"),
    [
        (None, ""),
        ("", ""),
        ("  one   line  ", "one line"),
        ("a\r\nb", "a\nb"),
        ("a\n\n\n\n b", "a\n\nb"),
        ("\n\na\n\n", "a"),
    ],
)
def test_paragraphs(raw, text):
    assert _paragraphs(raw) == text


@pytest.mark.property
@given(st.text())
def test_paragraphs_never_leave_long_gaps_or_edge_space(raw):
    text = _paragraphs(raw)
    assert "\n\n\n" not in text
    assert text == text.strip()
    assert all(line == " ".join(line.split()) for line in text.split("\n"))


@pytest.mark.parametrize(
    ("key", "words"),
    [("alreadyApplied", "already applied"), ("already_applied", "already applied"), ("placeName", "place name")],
)
def test_key_words(key, words):
    assert key_words(key) == words


@pytest.mark.parametrize(("value", "number"), [(3, 3), ("12", 12), (None, 0), ("x", 0), ([], 0)])
def test_whole_number(value, number):
    assert whole_number(value) == number


@pytest.mark.property
@given(st.integers())
def test_whole_number_keeps_any_integer(n):
    assert whole_number(n) == whole_number(str(n)) == n
