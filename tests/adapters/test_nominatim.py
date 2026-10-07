#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:15.926829
Revised: 2026/10/07 16:17:27.067186
"""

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
