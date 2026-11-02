#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:21.649519
Revised: 2026/11/02 08:41:12.827480

TCG+ answers that aren't shaped as expected, and what the search keeps out of its logs.
"""

import datetime as dt
import logging

import httpx
import pytest
import respx
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.adapters.official_site.client import FetchError, SiteClient
from bounty_board.adapters.tcg_plus.parser import parse_event, parse_event_list
from bounty_board.adapters.tcg_plus.source import EVENT_LIST_URL, TcgPlusEvents
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.pricing import Money

PARSER_LOG = "bounty_board.adapters.tcg_plus.parser"


def _raw(**overrides):
    base = {
        "id": 1,
        "organizer_id": 2,
        "organizer_name": "Store",
        "start_datetime": "2026-10-10T17:00:00",
        "timezone": "Europe/Madrid",
    }
    return base | overrides


def _page(events, total=None):
    return {"success": {"event_list": events, "total": len(events) if total is None else total}}


@pytest.mark.regression
@pytest.mark.parametrize("junk", [None, "text", 7, 1.5, True, [1, 2], [], ["x"]])
def test_an_item_that_is_not_an_event_is_skipped_with_a_warning(junk, caplog):
    """``raw.get`` on a null or string item raised ``AttributeError``, which wasn't caught: one odd item lost the
    whole page."""
    with caplog.at_level(logging.WARNING, PARSER_LOG):
        events, total = parse_event_list(_page([_raw(id=1), junk, _raw(id=3)], 3))
    assert [e.id for e in events] == [1, 3] and total == 3
    warnings = [r for r in caplog.records if r.levelno == logging.WARNING and r.name == PARSER_LOG]
    assert len(warnings) == 1 and "skipped unreadable TCG+ event" in warnings[0].message


def test_every_unreadable_item_gets_its_own_warning(caplog):
    with caplog.at_level(logging.WARNING, PARSER_LOG):
        events, _ = parse_event_list(_page([None, "x", {"id": "no"}, _raw(id=4)]))
    assert [e.id for e in events] == [4] and len(caplog.records) == 3


@pytest.mark.regression
@pytest.mark.parametrize("fee", ["Infinity", "-Infinity", "NaN", "sNaN", "1e999999999", "inf", "abc", "1,5"])
def test_a_fee_that_is_not_a_number_is_no_fee_not_a_lost_event(fee):
    """``int(Decimal("Infinity"))`` raised ``OverflowError`` (and "NaN" ``ValueError``), which skipped the whole event
    or, for Infinity, was not caught at all."""
    event = parse_event(_raw(entryFee=fee, entry_fee_currency_code="EUR"))
    assert event is not None and event.entry_fee is None


@pytest.mark.parametrize(("fee", "minor"), [("7.000", 700), (7, 700), ("0", 0), ("12.5", 1250)])
def test_a_fee_is_read_in_minor_units(fee, minor):
    assert parse_event(_raw(entryFee=fee, entry_fee_currency_code="eur")).entry_fee == Money(minor, "EUR")


@pytest.mark.regression
@given(st.one_of(st.none(), st.text(max_size=12), st.floats(), st.integers(), st.lists(st.integers(), max_size=2)))
def test_no_fee_value_makes_an_event_unreadable(fee):
    event = parse_event(_raw(entryFee=fee, entry_fee_currency_code="EUR"))
    assert event is not None and (event.entry_fee is None or event.entry_fee.amount_minor >= 0)


@given(
    st.lists(
        st.one_of(
            st.none(), st.text(max_size=5), st.integers(), st.dictionaries(st.text(max_size=4), st.none(), max_size=3)
        ),
        max_size=6,
    )
)
def test_a_list_of_anything_never_raises(items):
    events, total = parse_event_list(_page(items))
    assert events == [] and total == len(items)


@pytest.fixture
def tcg():
    with httpx.Client() as client:
        yield TcgPlusEvents(SiteClient(client))


@pytest.mark.regression
@pytest.mark.parametrize("status", [403, 404, 500])
@respx.mock
def test_a_failed_search_never_shows_the_home_position(tcg, caplog, status):
    """The search URL carries ``current_lat``/``current_lng``; the failure's log line and ``FetchError`` quoted it
    all, so the home position reached log files (shipped by diagnostics) and the check run's stored error."""
    respx.get(EVENT_LIST_URL).respond(status)
    centre = Coordinates(42.2406, -8.7207)
    # httpx itself is muted by logging_setup, so only the app's loggers are captured
    with caplog.at_level(logging.DEBUG, "bounty_board"), pytest.raises(FetchError) as raised:
        tcg.search(centre, 25, dt.date(2026, 10, 6), dt.date(2026, 12, 5))
    shown = str(raised.value) + repr(raised.value.__cause__) + caplog.text
    assert "42.2406" not in shown and "-8.7207" not in shown and "current_lat" not in shown


@respx.mock
def test_a_successful_search_never_logs_the_home_position(tcg, caplog):
    respx.get(EVENT_LIST_URL).respond(200, json=_page([_raw()]))
    with caplog.at_level(logging.DEBUG, "bounty_board"):  # httpx itself is muted by logging_setup
        tcg.search(Coordinates(42.2406, -8.7207), 25, dt.date(2026, 10, 6), dt.date(2026, 12, 5))
    assert "42.2406" not in caplog.text and "-8.7207" not in caplog.text
