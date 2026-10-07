#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 14:30:45.439277
Revised: 2026/10/07 16:17:27.617837
"""

import pytest

from bounty_board.domain.phone_countries import (
    PHONE_COUNTRIES,
    country_in_address,
    country_named,
    phone_country,
    search_phone_countries,
)


def test_countries_are_unique_upper_case_and_sorted_by_name():
    codes = [c.code for c in PHONE_COUNTRIES]
    assert len(codes) == len(set(codes)) and all(len(c) == 2 and c.isupper() for c in codes)
    assert [c.name for c in PHONE_COUNTRIES] == sorted(c.name for c in PHONE_COUNTRIES)


def test_lookup_ignores_case_and_spaces():
    spain = phone_country(" es ")
    assert spain is not None and spain.name == "Spain" and spain.dial_code == "+34"


def test_unknown_or_empty_country_is_none():
    assert phone_country("") is None and phone_country("ZZ") is None


def test_lookup_by_name_ignores_case_accents_and_spaces():
    assert country_named(" spain ") == phone_country("ES")
    assert country_named("Reunion") == phone_country("RE")


def test_unknown_partial_or_empty_name_is_none():
    assert country_named("") is None and country_named("Spa") is None and country_named("ES") is None


def test_country_names_are_unique_once_plain():
    assert len({country_named(c.name) for c in PHONE_COUNTRIES}) == len(PHONE_COUNTRIES)


def test_shared_dialling_codes_keep_one_entry_per_country():
    assert {c.code for c in PHONE_COUNTRIES if c.dial == 1} >= {"US", "CA", "PR"}


def test_search_with_nothing_typed_lists_every_country():
    assert search_phone_countries("  ") == PHONE_COUNTRIES


def test_search_matches_part_of_the_name_ignoring_case_and_accents():
    names = [c.name for c in search_phone_countries("REUNI")]
    assert names == ["Réunion"]
    assert "France" in [c.name for c in search_phone_countries("fra")]


def test_search_matches_the_exact_iso_code():
    assert phone_country("GB") in search_phone_countries("gb")


def test_search_matches_the_start_of_the_dialling_code_with_or_without_plus():
    assert {c.code for c in search_phone_countries("+34")} == {"ES"}
    assert {c.code for c in search_phone_countries("44")} >= {"GB", "JE", "GG", "IM"}
    assert all(str(c.dial).startswith("35") for c in search_phone_countries("35"))


def test_search_with_no_match_is_empty():
    assert search_phone_countries("atlantis") == ()


@pytest.mark.parametrize(
    ("address", "code"),
    [
        ("IFA, N-340, Elx, Spain", "ES"),
        ("Baltiska Hallen, Malmö, sweden.", "SE"),
        ("Indiana Convention Center, Indianapolis, IN 46225, USA", "US"),
        ("Lee Valley Athletics Centre, Meridian Way, London, UK", "GB"),
        ("Dubai Outlet Mall, Dubai, United Arab Emirates", "AE"),
        ("Centro, Ciudad de México, México", "MX"),
    ],
)
def test_country_in_address_reads_the_last_part(address, code):
    assert country_in_address(address).code == code


@pytest.mark.parametrize(
    "address",
    [
        "Osceola Heritage Park, Kissimmee, FL 34744",
        "ONE PIECE CARD GAME Official Shop Plano TX",
        "",
        "Spain Hall, Town",
    ],
)
def test_country_in_address_is_none_without_a_country_at_the_end(address):
    assert country_in_address(address) is None
