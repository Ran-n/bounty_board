#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:04.021694
Revised: 2026/10/05 11:15:04.021694

Player details and their validation.
"""

import datetime as dt

import pytest

from bounty_board.domain.players import PLAYER_FIELDS, Player, field_error

TODAY = dt.date(2026, 10, 5)


def test_names():
    assert Player(first_name="Ana", last_name="Lago").display_name == "Ana Lago"
    assert Player(first_name="Ana").full_name == "Ana"
    assert Player().display_name == "Unnamed player" and Player().full_name == ""


def test_cleaned_strips_every_text_field_and_keeps_the_id():
    player = Player(id=3, first_name="  Ana ", email=" a@b.example\t").cleaned()
    assert player == Player(id=3, first_name="Ana", email="a@b.example")


def test_every_copyable_field_exists_on_player():
    assert all(hasattr(Player(), name) for name, _ in PLAYER_FIELDS)


@pytest.mark.parametrize(
    ("name", "value", "ok"),
    [
        ("email", "ana@example.com", True),
        ("email", "ana@example", False),
        ("email", "not an email", False),
        ("phone", "+34 600 123 456", True),
        ("phone", "(555) 123-4567", True),
        ("phone", "call me", False),
        ("bandai_id", "0123456789", True),
        ("bandai_id", "ABC123", False),
        ("birth_date", "2001-04-23", True),
        ("birth_date", "23/04/2001", False),
        ("birth_date", "2027-01-01", False),
        ("first_name", "anything goes", True),
        ("email", "   ", True),  # empty is always fine
    ],
)
def test_field_error(name, value, ok):
    assert (field_error(name, value, TODAY) is None) is ok
