#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:04.021694
Revised: 2026/10/27 22:34:12.969873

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


def test_display_name_falls_back_to_the_username():
    assert Player(username="ana_lago").display_name == "ana_lago"
    assert Player(first_name="Ana", username="ana_lago").display_name == "Ana"


def test_cleaned_strips_every_text_field_and_keeps_the_id():
    player = Player(id=3, first_name="  Ana ", email=" a@b.example\t").cleaned()
    assert player == Player(id=3, first_name="Ana", email="a@b.example")


def test_phone_country_code_and_full_phone_come_from_the_country():
    assert Player(phone_country="ES", phone="600 000 000").phone_country_code == "+34"
    assert Player(phone_country="ES", phone="600 000 000").full_phone == "+34 600 000 000"
    assert Player(phone_country="CA").phone_country_code == "+1"
    assert Player(phone="600").full_phone == "600" and Player(phone="600").phone_country_code == ""
    assert Player(phone_country="ES").full_phone == ""


@pytest.mark.parametrize(
    ("player", "handle"),
    [
        (Player(first_name="Ana", last_name="Lago", username="ana_lago"), "ana_lago"),
        (Player(first_name="Ana", last_name="Lago"), "Ana Lago"),
        (Player(), "Unnamed player"),
    ],
)
def test_handle_is_the_username_else_the_name(player, handle):
    assert player.handle == handle


def test_cleaned_leaves_the_switches_alone():
    player = Player(email_alerts=True, alert_email=" a@b.example ").cleaned()
    assert player.email_alerts is True and player.alert_email == "a@b.example"


@pytest.mark.parametrize(
    ("player", "contacts"),
    [
        (Player(email="a@b.example"), {}),  # an email alone doesn't send alerts
        (Player(email="a@b.example", email_alerts=True), {"email": "a@b.example"}),
        (Player(email="a@b.example", alert_email="c@d.example", email_alerts=True), {"email": "c@d.example"}),
        (Player(email_alerts=True), {}),  # nowhere to send
        (Player(telegram_chat_id="77", telegram_alerts=True), {"telegram": "77"}),
        (Player(telegram_chat_id="77"), {}),  # kept, but switched off
    ],
)
def test_contacts_reuse_the_email_unless_another_is_given(player, contacts):
    assert player.contacts == contacts


def test_cleaned_upper_cases_the_phone_country():
    assert Player(phone_country=" es ").cleaned().phone_country == "ES"


def test_every_copyable_field_exists_on_player():
    assert all(hasattr(Player(), name) for name in PLAYER_FIELDS)


@pytest.mark.parametrize(
    ("name", "value", "ok"),
    [
        ("email", "ana@example.com", True),
        ("email", "ana@example", False),
        ("email", "not an email", False),
        ("phone", "+34 600 123 456", True),
        ("phone", "(555) 123-4567", True),
        ("phone", "call me", False),
        ("phone_country", "ES", True),
        ("phone_country", "es", True),
        ("phone_country", "+34", False),
        ("phone_country", "Spain", False),
        ("phone_country", "ZZ", False),
        ("country", "Spain", True),
        ("country", "réunion", True),
        ("country", "ES", False),
        ("country", "Narnia", False),
        ("username", "Ana_Lago 99!", True),
        ("bandai_id", "0123456789", True),
        ("bandai_id", "ABC123", False),
        ("birth_date", "2001-04-23", True),
        ("birth_date", "23/04/2001", False),
        ("birth_date", "2027-01-01", False),
        ("first_name", "anything goes", True),
        ("alert_email", "ana@example.com", True),
        ("alert_email", "ana@example", False),
        ("telegram_chat_id", "424242", True),
        ("telegram_chat_id", "-100123", True),
        ("telegram_chat_id", "@ana", False),
        ("email", "   ", True),  # empty is always fine
    ],
)
def test_field_error(name, value, ok):
    assert (field_error(name, value, TODAY) is None) is ok
