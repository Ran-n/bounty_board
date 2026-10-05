#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:17.750288
Revised: 2026/10/05 11:14:45.618178
"""

import pytest

from bounty_board.domain.events import OTHER_TOURNAMENT, city_of, normalize, tournament_type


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


@pytest.mark.parametrize(
    ("title", "kind"),
    [
        ("Championship 26-27 Regionals Season 2", "Regional"),
        ("Treasure Cup December 2026", "Treasure Cup"),
        ("Large Scale Extra Grand Battle 2026", "Extra Grand Battle"),
        ("CS26-27 Store Championship October", OTHER_TOURNAMENT),
        ("", OTHER_TOURNAMENT),
    ],
)
def test_tournament_type_from_page_title(title, kind):
    assert tournament_type(title) == kind
