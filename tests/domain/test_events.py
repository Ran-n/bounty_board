#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:17.750288
Revised: 2026/10/19 12:47:19.510075
"""

import pytest

from bounty_board.domain.events import (
    EVENT_LEVELS,
    OTHER_TOURNAMENT,
    EventPage,
    city_of,
    event_level,
    normalize,
    tournament_type,
)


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


@pytest.mark.parametrize(
    ("title", "kind", "level"),
    [
        ("CS26-27 Store Championship October (Season 2)", "Tournament", "store"),
        ("Store Tournament 2026 Vol. 4", "Tournament", "store"),
        ("Extra Grand Battle for Stores 2026 September-October", "Tournament", "store"),
        ("Pirates Party 2026 Vol. 3", "Regularly Held, Beginner", "store"),
        (
            "Pirates League: ONE PIECE CARD GAME Official Shop Edition 2026",
            "Official Shop Only, Tournament",
            "official_shop",
        ),
        ("Championship 26-27 Regionals Season 2", "Tournament", "regional"),
        ("Championship 26-27 Regionals Season 2 Side Event Prize Wall", "Tournament", "regional"),
        ("Treasure Cup December 2026", "Tournament", "regional"),
        ("Large Scale Extra Grand Battle 2026", "OFFICIAL EVENTS, Tournament", "regional"),
        ("Championship 26-27 Finals Season 2", "Tournament", "major"),
        ("Championship 26-27 S1 Last Chance Qualifier", "Tournament", "major"),
        ("BANDAI CARD GAMES Fest 26-27 in LONDON", "OFFICIAL EVENTS, Tournament", "major"),
        ("Spiel Essen 2026", "Convention Event, Demo", "convention"),
        ("ONE PIECE CARD GAME MALL TOUR 2026", "Convention Event, Demo", "convention"),
        ("Something new", "Demo", "other"),
    ],
)
def test_event_level_from_title_and_kinds(title, kind, level):
    assert level in EVENT_LEVELS
    assert event_level(EventPage(url="u", title=title, kind=kind, period="")) == level
