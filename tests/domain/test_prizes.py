#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.697532
Revised: 2026/10/05 12:50:20.236124

Prize table helpers.
"""

from bounty_board.domain.events import FieldChange
from bounty_board.domain.prizes import (
    PRIZES_FIELD,
    PrizePicture,
    PrizeTier,
    describe,
    headline,
    pictures_for,
    prize_change,
    unmatched,
)


def test_headline_is_the_champions_first_item():
    table = (PrizeTier("Participation", ("Booster x6",)), PrizeTier("Champion", ("Playmat", "Card set")))
    assert headline(table) == "Champion: Playmat"


def test_headline_skips_empty_tiers_and_handles_no_table():
    assert headline((PrizeTier("Top 8", ("Promo",)), PrizeTier("Champion", ()))) == "Top 8: Promo"
    assert headline(()) == ""


def test_pictures_match_items_despite_counts_spacing_and_notes():
    gallery = (
        PrizePicture("Promotion Playmat -Regional 26-27 Champion", ("mat.webp",)),
        PrizePicture("Event Pack Vol.9", ("pack.webp", "card.webp")),
        PrizePicture("CS26-27 Top 16 OP15-109 Nico Robin", ("robin.webp",)),
    )
    assert pictures_for("Promotion Playmat -Regional 26-27 Champion- x1", gallery) == ("mat.webp",)
    assert pictures_for("Event Pack Vol. 9 x1", gallery) == ("pack.webp", "card.webp")
    assert pictures_for("CS26-27 Top 16 OP15-109 Nico Robinx1", gallery) == ("robin.webp",)
    assert pictures_for("OPCG Booster Pack x6 *Which booster pack may vary", gallery) == ()


def test_unmatched_pictures_are_the_ones_no_item_claims():
    table = (PrizeTier("Champion", ("Playmat x1",)),)
    gallery = (PrizePicture("Playmat", ("a",)), PrizePicture("Featured cards", ("b",)))
    assert unmatched(table, gallery) == (PrizePicture("Featured cards", ("b",)),)


def test_describe_lists_tiers_champion_first():
    table = (PrizeTier("Top 8", ("Pack x2",)), PrizeTier("Champion", ("Playmat", "Sleeves")))
    assert describe(table) == "Champion: Playmat, Sleeves | Top 8: Pack x2"
    assert describe(()) == ""


def test_prize_change_only_when_the_table_differs():
    old = (PrizeTier("Champion", ("Playmat",)),)
    new = (PrizeTier("Champion", ("Playmat", "Trophy")),)
    assert prize_change(old, old) is None
    assert prize_change(old, new) == FieldChange(PRIZES_FIELD, "Champion: Playmat", "Champion: Playmat, Trophy")
