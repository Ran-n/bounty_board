#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:21.287347
Revised: 2026/11/02 08:41:12.495228

``SiteClient``: what it logs and reports about a URL, and its tries again.
"""

import logging

import httpx
import pytest
import respx

from bounty_board.adapters.official_site.client import FetchError, PageMissingError, SiteClient

URL = "https://example.test/api/list"
HOME = "current_lat=42.2406&current_lng=-8.7207"


@pytest.fixture
def site():
    with httpx.Client() as client:
        yield SiteClient(client)


@pytest.mark.regression
@pytest.mark.parametrize("status", [403, 404, 500])
@respx.mock
def test_a_failure_never_shows_the_query_in_the_log_or_the_error(site, caplog, status):
    """The full URL, ``current_lat``/``current_lng`` (the user's home) included, went to the log file and into the
    ``FetchError`` text, which is stored in the database and shown."""
    respx.get(URL).respond(status)
    with (
        caplog.at_level(logging.DEBUG, "bounty_board.adapters.official_site.client"),
        pytest.raises(FetchError) as raised,
    ):
        site.fetch(f"{URL}?{HOME}")
    for shown in (str(raised.value), caplog.text):
        assert "42.2406" not in shown and "-8.7207" not in shown and "current_l" not in shown
    assert URL in str(raised.value)
    assert [r.levelno for r in caplog.records] == [logging.WARNING]
    assert caplog.records[0].name == "bounty_board.adapters.official_site.client"


@pytest.mark.regression
@respx.mock
def test_a_network_failure_never_shows_the_query(site, caplog):
    respx.get(URL).mock(side_effect=httpx.ConnectError("down"))
    with (
        caplog.at_level(logging.WARNING, "bounty_board.adapters.official_site.client"),
        pytest.raises(FetchError) as raised,
    ):
        site.fetch(f"{URL}?{HOME}")
    assert "42.2406" not in str(raised.value) + caplog.text and "ConnectError" in str(raised.value)


@respx.mock
def test_a_success_is_logged_without_the_query(site, caplog):
    respx.get(URL).respond(200, text="abc")
    with caplog.at_level(logging.DEBUG, "bounty_board.adapters.official_site.client"):
        assert site.fetch(f"{URL}?{HOME}") == "abc"
    assert "42.2406" not in caplog.text and "3 bytes" in caplog.text


@respx.mock
def test_a_missing_page_is_told_apart(site):
    respx.get(URL).respond(404)
    with pytest.raises(PageMissingError):
        site.fetch(URL)


@pytest.mark.regression
@respx.mock
def test_a_page_that_fails_for_a_moment_is_tried_again(site, pauses):
    """One dropped connection or 503 failed the whole check; reads are now tried up to three times."""
    route = respx.get(URL).mock(
        side_effect=[httpx.ConnectError("down"), httpx.Response(503), httpx.Response(200, text="ok")]
    )
    assert site.fetch(URL) == "ok"
    assert route.call_count == 3 and len(pauses) == 2


@respx.mock
def test_a_page_that_keeps_failing_is_a_fetch_error_after_three_tries(site):
    route = respx.get(URL).respond(503)
    with pytest.raises(FetchError, match="HTTP 503"):
        site.fetch(URL)
    assert route.call_count == 3


@respx.mock
def test_a_page_that_is_forbidden_is_not_tried_again(site, pauses):
    route = respx.get(URL).respond(403)
    with pytest.raises(FetchError):
        site.fetch(URL)
    assert route.call_count == 1 and pauses == []


@pytest.mark.regression
def test_an_address_httpx_cannot_parse_is_a_fetch_error(site, caplog):
    """A scraped link with a control character raised httpx.InvalidURL, outside the error types the check handles."""
    with pytest.raises(FetchError, match="unreadable address"):
        site.fetch("https://example.test/a\x00b")
    assert "unreadable address" in caplog.text
