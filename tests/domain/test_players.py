#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:04.021694
Revised: 2026/11/15 02:47:42.676224

Player details and their validation.
"""

import datetime as dt

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.players import ALERT_SWITCHES, EDITABLE_FIELDS, PLAYER_FIELDS, Player, field_error

TODAY = dt.date(2026, 10, 5)


def test_names():
    assert Player(first_name="Ana", last_name="Lago").display_name == "Ana Lago"
    assert Player(first_name="Ana").full_name == "Ana"
    assert Player().display_name == "Unnamed player" and Player().full_name == ""


def test_display_name_falls_back_to_the_username():
    assert Player(username="ana_lago").display_name == "ana_lago"
    assert Player(first_name="Ana", username="ana_lago").display_name == "Ana"


def test_stored_id_is_the_id_once_saved_and_refuses_an_unsaved_player():
    assert Player(id=7).stored_id == 7
    with pytest.raises(ValueError, match="no stored id"):
        _ = Player(first_name="Ana").stored_id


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


@pytest.mark.regression
@pytest.mark.parametrize("value", ["20000101", "2000-W01-1", "2000W011", "2000-1-1", "٢٠٠٠-٠١-٠١", "2000-01-01T00"])
def test_birth_date_must_be_exactly_yyyy_mm_dd(value):
    """``date.fromisoformat`` accepts basic and week forms, so "20000101" was saved though documented YYYY-MM-DD."""
    assert field_error("birth_date", value, TODAY) is not None


def test_birth_date_with_a_day_that_does_not_exist_is_rejected():
    assert field_error("birth_date", "2001-02-30", TODAY) is not None


@pytest.mark.property
@given(st.dates(min_value=dt.date(1900, 1, 1), max_value=TODAY))
def test_any_past_date_in_iso_form_is_accepted(day):
    assert field_error("birth_date", day.isoformat(), TODAY) is None


@pytest.mark.property
@given(st.dates(min_value=dt.date(1900, 1, 1), max_value=TODAY))
def test_any_other_rendering_of_a_date_is_rejected(day):
    assert field_error("birth_date", day.strftime("%Y%m%d"), TODAY) is not None


@pytest.mark.regression
@pytest.mark.parametrize("value", ["²", "12³", "١٢٣"])
def test_bandai_id_takes_ascii_digits_only(value):
    """``str.isdigit`` is true for superscripts like "²", so they passed as a BANDAI ID."""
    assert field_error("bandai_id", value, TODAY) is not None


@pytest.mark.property
@given(st.text(max_size=30))
def test_bandai_id_is_accepted_exactly_when_it_is_ascii_digits(text):
    value = text.strip()
    ok = field_error("bandai_id", text, TODAY) is None
    assert ok == (value == "" or (value.isascii() and value.isdigit()))


def test_editable_fields_are_the_saved_text_fields():
    assert "phone_country" in EDITABLE_FIELDS and "alert_email" in EDITABLE_FIELDS
    assert not {"id", "phone_country_code", *ALERT_SWITCHES} & set(EDITABLE_FIELDS)
