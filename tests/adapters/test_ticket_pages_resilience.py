#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:22.367558
Revised: 2026/11/02 08:41:13.526632

Ticket pages: structured data that can't be followed, reads that fail for a moment, and URLs kept out of messages.
"""

import logging

import httpx
import pytest
import respx
from hypothesis import given, settings
from hypothesis import strategies as st

from bounty_board.adapters.ticket_pages import HttpTicketPages, offer_lines
from bounty_board.application.ports.tickets import TicketPageError

URL = "https://shop.test/event"


@pytest.fixture
def pages():
    with httpx.Client() as client:
        yield HttpTicketPages(client)


def _ld(block: str) -> str:
    return f'<script type="application/ld+json">{block}</script>'


@pytest.mark.regression
@pytest.mark.parametrize("depth", [5_000, 100_000])
def test_deeply_nested_structured_data_is_skipped_not_a_crash(depth):
    """``json.loads`` of deeply nested JSON-LD raises ``RecursionError``, which isn't a ``ValueError``: one hostile
    or broken block aborted the whole price read."""
    good = _ld('{"@type":"Offer","name":"Entry","price":"5","priceCurrency":"EUR"}')
    assert offer_lines(_ld("[" * depth + "]" * depth) + good) == ["Entry Price: 5 EUR"]


def test_structured_data_nested_past_the_walkers_depth_is_skipped_too():
    """Parsed fine by ``json`` but deep for the offer search's own recursion: a list in every case, never a crash."""
    depth = 400
    block = '{"a":' * depth + '{"@type":"Offer","price":"1","priceCurrency":"EUR"}' + "}" * depth
    assert isinstance(offer_lines(_ld(block)), list)


@given(st.text(alphabet='[]{}:," 1a', max_size=40))
@settings(max_examples=200)
def test_any_structured_data_block_gives_lines_or_nothing(block):
    assert isinstance(offer_lines(_ld(block)), list)


@pytest.mark.regression
@respx.mock
def test_a_page_that_fails_for_a_moment_is_tried_again(pages, pauses):
    """Reads were single-shot: one 503 left an event without a price until the next check."""
    route = respx.get(URL).mock(side_effect=[httpx.Response(503), httpx.Response(200, html="<p>Price: 5</p>")])
    assert pages.read(URL).text == "Price: 5"
    assert route.call_count == 2 and len(pauses) == 1


@respx.mock
def test_a_page_that_stays_down_is_a_ticket_page_error_after_three_tries(pages):
    route = respx.get(URL).respond(502)
    with pytest.raises(TicketPageError, match="HTTP 502"):
        pages.read(URL)
    assert route.call_count == 3


@respx.mock
def test_a_forbidden_page_is_not_tried_again(pages, pauses):
    route = respx.get(URL).respond(403)
    with pytest.raises(TicketPageError):
        pages.read(URL)
    assert route.call_count == 1 and pauses == []


@respx.mock
def test_the_query_stays_out_of_the_message_and_the_log(pages, caplog):
    respx.get(URL).respond(404)
    with (
        caplog.at_level(logging.WARNING, "bounty_board.adapters.ticket_pages"),
        pytest.raises(TicketPageError) as raised,
    ):
        pages.read(f"{URL}?token=s3cret")
    assert "s3cret" not in str(raised.value) + caplog.text and URL in str(raised.value)
