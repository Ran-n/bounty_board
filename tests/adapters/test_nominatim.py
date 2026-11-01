#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:15.926829
Revised: 2026/11/01 17:05:19.925043
"""

import importlib.metadata

import httpx
import pytest
import respx

from bounty_board.adapters.nominatim.geocoder import NOMINATIM_URL, NominatimGeocoder, candidate_queries
from bounty_board.application.ports.geocoding import GeocodeError
from bounty_board.domain.geo import Coordinates, Place


@pytest.fixture
def geocoder():
    with httpx.Client() as client:
        yield NominatimGeocoder(client, min_interval_s=0)


def test_candidate_queries_shorten_and_dedupe():
    assert candidate_queries("Hall, Street 1, Elx, Spain") == [
        "Hall, Street 1, Elx, Spain",
        "Street 1, Elx, Spain",
        "Elx, Spain",
    ]
    assert candidate_queries("Vigo, Spain") == ["Vigo, Spain"]
    assert candidate_queries("") == []


@pytest.mark.parametrize(
    ("venue", "fallback"),
    [
        ("Niagara Falls Convention Centre - Peller Estates Ballroom ABCD", "Niagara Falls Convention Centre"),
        ("Oklahoma City Convention Center Exhibit Hall D", "Oklahoma City Convention Center"),
        ("Hilton Ballroom 3, Leeds, UK", "Hilton, Leeds, UK"),
        ("Grand Hotel Salon B", "Grand Hotel"),
    ],
)
def test_candidate_queries_drop_rooms_from_the_venue_name(venue, fallback):
    assert candidate_queries(venue)[1] == fallback  # tried before dropping to "City, Country"


def test_candidate_queries_keep_words_that_only_start_like_a_room():
    assert candidate_queries("Hallmark Centre, Leeds, UK") == ["Hallmark Centre, Leeds, UK", "Leeds, UK"]


@respx.mock
def test_falls_back_to_shorter_query(geocoder):
    route = respx.get(NOMINATIM_URL)
    route.side_effect = [
        httpx.Response(200, json=[]),
        httpx.Response(200, json=[{"lat": "38.26", "lon": "-0.70", "address": {"country_code": "es"}}]),
    ]
    assert geocoder.locate("Hall, Street 1, Elx, Spain") == Place(Coordinates(38.26, -0.70), "ES")
    assert route.calls[0].request.headers["User-Agent"].startswith("bounty_board/")
    assert route.calls[1].request.url.params["q"] == "Street 1, Elx, Spain"
    assert route.calls[1].request.url.params["addressdetails"] == "1"


@respx.mock
def test_match_without_address_details_has_no_country(geocoder):
    respx.get(NOMINATIM_URL).respond(200, json=[{"lat": "1", "lon": "2"}])
    assert geocoder.locate("Somewhere") == Place(Coordinates(1, 2), "")


@respx.mock
def test_not_found(geocoder):
    respx.get(NOMINATIM_URL).respond(200, json=[])
    assert geocoder.locate("Atlantis, Ocean") is None


@respx.mock
def test_service_errors_raise(geocoder):
    respx.get(NOMINATIM_URL).respond(429)
    with pytest.raises(GeocodeError):
        geocoder.locate("Vigo, Spain")
    respx.get(NOMINATIM_URL).respond(200, text="not json")
    with pytest.raises(GeocodeError):
        geocoder.locate("Vigo, Spain")


@pytest.mark.regression
@respx.mock
@pytest.mark.parametrize(
    "body",
    [
        {"error": {"code": 400, "message": "bad"}},
        [{"lon": "1"}],
        [{"lat": "north", "lon": "1"}],
        [{"lat": None, "lon": "1"}],
        ["not an object"],
    ],
)
def test_an_unreadable_answer_is_a_geocode_error(geocoder, body):
    """A JSON error object or a result without usable coordinates used to escape as KeyError/TypeError/ValueError."""
    respx.get(NOMINATIM_URL).respond(200, json=body)
    with pytest.raises(GeocodeError):
        geocoder.locate("Vigo, Spain")


@pytest.mark.regression
@respx.mock
def test_the_user_agent_carries_the_installed_version(geocoder):
    """The User-Agent used to say bounty_board/0.1 whatever version was running."""
    route = respx.get(NOMINATIM_URL).respond(200, json=[])
    geocoder.locate("Vigo, Spain")
    agent = route.calls[0].request.headers["User-Agent"]
    assert agent == f"bounty_board/{importlib.metadata.version('bounty-board')} (event watcher; ran.hash@proton.me)"
    assert "/0.1 " not in agent


@respx.mock
def test_waits_out_the_minimum_interval_between_requests(monkeypatch):
    slept: list[float] = []
    monkeypatch.setattr("bounty_board.adapters.nominatim.geocoder.time.sleep", slept.append)
    respx.get(NOMINATIM_URL).respond(200, json=[])
    with httpx.Client() as client:
        slow = NominatimGeocoder(client, min_interval_s=1000)
        slow.locate("Vigo, Spain")
        slow.locate("Vigo, Spain")
    assert slept and all(0 < wait <= 1000 for wait in slept)
