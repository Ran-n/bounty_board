#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.697532
Revised: 2026/10/05 11:14:49.650444

Prize table helpers.
"""

from bounty_board.domain.prizes import PrizePicture, PrizeTier, headline, pictures_for, unmatched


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
