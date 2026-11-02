#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:22.007293
Revised: 2026/11/02 08:41:13.178564

The place the geocoder is asked about can be the user's home: it stays out of the log and of its errors.
"""

import logging

import httpx
import pytest
import respx

from bounty_board.adapters.nominatim.geocoder import NOMINATIM_URL, NominatimGeocoder
from bounty_board.application.ports.geocoding import GeocodeError

LOG = "bounty_board.adapters.nominatim.geocoder"
HOME = "Rúa Secreta 12, Vigo, Spain"


@pytest.fixture
def geocoder():
    with httpx.Client() as client:
        yield NominatimGeocoder(client, min_interval_s=0)


@pytest.mark.regression
@respx.mock
def test_a_match_is_not_logged_with_the_place_above_debug(geocoder, caplog):
    """ "geocoded 'Rúa Secreta 12, Vigo, Spain' via ..." was logged at INFO, into log files shipped by diagnostics."""
    respx.get(NOMINATIM_URL).respond(200, json=[{"lat": "1", "lon": "2", "address": {"country_code": "es"}}])
    with caplog.at_level(logging.DEBUG, LOG):
        assert geocoder.locate(HOME) is not None
    assert "Secreta" not in caplog.text and "Vigo" not in caplog.text
    assert caplog.records and all(r.levelno == logging.DEBUG and r.name == LOG for r in caplog.records)


@pytest.mark.regression
@respx.mock
def test_no_match_is_warned_without_the_place(geocoder, caplog):
    respx.get(NOMINATIM_URL).respond(200, json=[])
    with caplog.at_level(logging.DEBUG, LOG):
        assert geocoder.locate(HOME) is None
    warnings = [r for r in caplog.records if r.levelno == logging.WARNING]
    assert len(warnings) == 1 and "Secreta" not in caplog.text and "Vigo" not in caplog.text


@pytest.mark.regression
@pytest.mark.parametrize("status", [403, 429, 500])
@respx.mock
def test_a_failure_does_not_quote_the_url_in_the_log_or_the_error(geocoder, caplog, status):
    """httpx's own text for a bad status quotes the whole URL, ``q=<the place>`` included."""
    respx.get(NOMINATIM_URL).respond(status)
    with (
        caplog.at_level(logging.DEBUG, LOG),
        pytest.raises(GeocodeError) as raised,
    ):
        geocoder.locate(HOME)
    shown = str(raised.value) + caplog.text
    assert "Secreta" not in shown and "Vigo" not in shown and f"HTTP {status}" in str(raised.value)


@respx.mock
def test_an_unreadable_answer_is_logged_without_the_place(geocoder, caplog):
    respx.get(NOMINATIM_URL).respond(200, json=[{"lon": "1"}])
    with (
        caplog.at_level(logging.DEBUG, LOG),
        pytest.raises(GeocodeError),
    ):
        geocoder.locate(HOME)
    assert "Secreta" not in caplog.text and "Vigo" not in caplog.text
    assert any(r.levelno == logging.WARNING for r in caplog.records)


@respx.mock
def test_a_network_failure_is_a_geocode_error_without_the_place(geocoder, caplog):
    respx.get(NOMINATIM_URL).mock(side_effect=httpx.ConnectError("down"))
    with (
        caplog.at_level(logging.DEBUG, LOG),
        pytest.raises(GeocodeError, match="ConnectError"),
    ):
        geocoder.locate(HOME)
    assert "Secreta" not in caplog.text
