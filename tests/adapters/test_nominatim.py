#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:15.926829
Revised: 2026/10/04 16:56:05.074529
"""

import httpx
import pytest
import respx

from bounty_board.adapters.nominatim.geocoder import NOMINATIM_URL, NominatimGeocoder, candidate_queries
from bounty_board.application.ports.geocoding import GeocodeError
from bounty_board.domain.geo import Coordinates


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


@respx.mock
def test_falls_back_to_shorter_query(geocoder):
    route = respx.get(NOMINATIM_URL)
    route.side_effect = [
        httpx.Response(200, json=[]),
        httpx.Response(200, json=[{"lat": "38.26", "lon": "-0.70"}]),
    ]
    assert geocoder.locate("Hall, Street 1, Elx, Spain") == Coordinates(38.26, -0.70)
    assert route.calls[0].request.headers["User-Agent"].startswith("bounty_board/")
    assert route.calls[1].request.url.params["q"] == "Street 1, Elx, Spain"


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
