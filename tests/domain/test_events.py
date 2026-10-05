#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:17.750288
Revised: 2026/10/04 16:56:05.910674
"""

import pytest

from bounty_board.domain.events import city_of, normalize


@pytest.mark.parametrize(
    ("venue", "city"),
    [
        ("Lee Valley Athletics Centre, Meridian Way, London, UK", "London, UK"),
        (
            "Indiana Convention Center, 200 South Capitol Avenue, Suite 300, Indianapolis, IN 46225, USA.",
            "Indianapolis, USA",
        ),
        ("PVA EXPO PRAHA, Beranových 667, 199 00 Praha 9, Czechia", "Praha, Czechia"),
        ("Westin, Krsnjavoga, Zagreb, Croatia", "Zagreb, Croatia"),
        ("Somewhere", "Somewhere"),
        ("", ""),
    ],
)
def test_city_of(venue, city):
    assert city_of(venue) == city


def test_normalize_collapses_space_and_case():
    assert normalize("  PPG  Event\tManagement ") == "ppg event management"
