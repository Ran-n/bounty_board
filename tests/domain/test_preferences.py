#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:18.048077
Revised: 2026/10/04 16:56:06.056467
"""

import pytest

from bounty_board.domain.preferences import Settings, from_dict, to_dict


def test_defaults():
    s = Settings()
    assert s.regions == ["Europe"] and s.remind_days_before == 14 and s.theme == "gruvbox"


def test_round_trip():
    s = Settings(regions=["Oceania"], event_keywords=["fest"])
    s.email.sender = "me@x.test"
    s.home.latitude, s.home.longitude = 1.0, 2.0
    assert from_dict(to_dict(s)) == s


def test_missing_keys_get_defaults_and_unknown_keys_are_ignored():
    s = from_dict({"regions": ["*"], "email": {"enabled": True}, "obsolete": 1})
    assert s.regions == ["*"] and s.email.enabled and s.email.smtp_port == 465


def test_nested_value_of_wrong_type_is_rejected():
    with pytest.raises(TypeError):
        from_dict({"email": "nope"})


@pytest.mark.parametrize(
    ("regions", "region", "follows"),
    [
        (["Europe"], "Europe", True),
        (["europe"], "Europe", True),
        (["Europe"], "Oceania", False),
        (["*"], "Oceania", True),
    ],
)
def test_follows_region(regions, region, follows):
    assert Settings(regions=regions).follows_region(region) is follows


@pytest.mark.parametrize(
    ("keywords", "text", "matches"),
    [
        ([], "anything", True),
        (["fest"], "BANDAI Card Games FEST", True),
        (["treasure"], "Regionals", False),
        ([" "], "x", True),
    ],
)
def test_matches_keywords(keywords, text, matches):
    assert Settings(event_keywords=keywords).matches_keywords(text) is matches


def test_home_is_set():
    s = Settings()
    assert not s.home.is_set
    s.home.latitude, s.home.longitude = 0.0, 0.0
    assert s.home.is_set
