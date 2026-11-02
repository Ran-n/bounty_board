#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:33:20.353978
Revised: 2026/11/02 08:41:09.960818

Region inference for single-venue pages.
"""

import string

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.world_regions import _BY_CODE, _US_STATES, OTHER_REGION, region_of


@pytest.mark.parametrize(
    ("address", "region"),
    [
        ("The Concourse Convention Center, Dubai Outlet Mall, Dubai, United Arab Emirates", "Middle East"),
        ("Messe Essen, Messeplatz 1, 45131 Essen, Germany", "Europe"),
        ("Jaarbeurs Utrecht, Utrecht, netherlands.", "Europe"),
        ("Orange County Convention Center, 9800 International Dr, Orlando, FL 32819", "North America"),
        ("ExCel London Hall 1-11, Royal Victoria Dock, 1 Western Gateway, London E16 1XL", "Europe"),
        ("Somewhere, Toronto, Canada", "North America"),
        ("Centro, Ciudad de México, Mexico", "Latin America"),
        ("Darling Harbour, Sydney, Australia", "Oceania"),
        ("Hall 2, Birmingham, UK", "Europe"),
        ("Booth 5, Riyadh, Saudi Arabia", "Middle East"),
    ],
)
def test_region_from_the_country_or_postal_code(address, region):
    assert region_of(address) == region


@pytest.mark.parametrize("address", ["", "  ,  ", "Parc des Expositions, 75015 Paris", "Tokyo Big Sight, Japan"])
def test_unknown_or_uncovered_countries_are_other(address):
    assert region_of(address) == OTHER_REGION


@pytest.mark.regression
@pytest.mark.parametrize(
    ("address", "region"),
    [
        ("Expo, Prague, Czech Republic", "Europe"),
        ("Jaarbeurs, Utrecht, Holland", "Europe"),
        ("Hall, Istanbul, Türkiye", "Europe"),
        ("Hall, Istanbul, Turkey", "Europe"),
        ("Messe, Berlin, Germany", "Europe"),
        ("Hall, Madrid, ES", "Europe"),
        ("Hall, Lisbon, PT", "Europe"),
        ("Hall, Dublin, IE", "Europe"),
        ("Hall, Manchester, Great Britain", "Europe"),
        ("Hall, Austin, USA", "North America"),
        ("Hall, Austin, US", "North America"),
        ("Hall, Seoul, Korea", OTHER_REGION),
        ("Hall, Abidjan, Ivory Coast", OTHER_REGION),
    ],
)
def test_alias_countries_and_iso_codes_are_not_read_as_other_or_us_states(address, region):
    """ "Prague, Czech Republic" was Other (only "Czechia" was known), and so was a bare country code such as
    "Madrid, ES"."""
    assert region_of(address) == region


@pytest.mark.parametrize(
    "address",
    [
        "Hall, Austin, TX",
        "Hall, Orlando, FL",
        "Hall, Orlando, FL 32819",
        "Shop Plano TX",
        "Hall, Dover, DE 19901",
        "3333 Buford Dr, Buford, GA",
        "Convention Center, Indianapolis, IN",
        "Fairplex, Pomona, CA",
    ],
)
def test_us_states_are_still_read_when_us_shaped(address):
    assert region_of(address) == "North America"


@pytest.mark.property
@given(st.sampled_from(sorted(_BY_CODE.keys() - _US_STATES)), st.text(alphabet=string.ascii_letters + " ", max_size=20))
def test_a_trailing_iso_code_gives_that_countrys_region(code, city):
    """A code that is also a US state is the state (see test_us_states_are_still_read_when_us_shaped)."""
    assert region_of(f"{city.strip() or 'Town'}, {code}") == _BY_CODE[code]


@pytest.mark.property
@given(st.text(max_size=80))
def test_region_of_never_raises_and_always_names_a_region(address):
    assert region_of(address) in {*_BY_CODE.values(), OTHER_REGION}


@pytest.mark.regression
@pytest.mark.parametrize("address", [".", "Hall, ..", " . , ."])
def test_a_last_part_of_only_dots_does_not_crash(address):
    """ "." left an empty last part after the dot was stripped, and ``rsplit()[-1]`` raised IndexError."""
    assert region_of(address) == OTHER_REGION
