#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:33:20.353978
Revised: 2026/10/06 11:33:20.353978

Region inference for single-venue pages.
"""

import pytest

from bounty_board.domain.world_regions import OTHER_REGION, region_of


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
