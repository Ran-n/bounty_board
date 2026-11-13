#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:52.817298
Revised: 2026/11/13 18:03:03.942889

Version numbers of releases, compared as numbers, and which release is worth offering.
"""

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.updates import Release, Version, parse_version, update_to_offer, version_or_none

PAGE = "https://example.test/releases/v1.0.0"


def rel(version: str, zip_url: str | None = None, checksum_url: str | None = None) -> Release:
    return Release(parse_version(version), PAGE, zip_url, checksum_url)


@pytest.mark.parametrize("text", ["v1.2.3", "1.2.3", " 1.2.3 "])
def test_a_tag_or_a_plain_version_parses(text):
    assert parse_version(text) == Version(1, 2, 3)


@pytest.mark.parametrize("text", ["1.2", "v1.2.3-rc1", "unknown", "", "1.2.3.456", "V1.2.3", "1.x.3", "١.٢.٣"])
def test_anything_else_is_refused(text):
    with pytest.raises(ValueError, match="not a version number"):
        parse_version(text)


def test_versions_compare_as_numbers_not_text():
    assert parse_version("0.10.0") > parse_version("0.9.0")
    assert parse_version("1.0.0") > parse_version("0.99.99")


def test_a_version_prints_without_the_v():
    assert str(parse_version("v0.16.1")) == "0.16.1"


def test_version_or_none_gives_none_for_text_that_is_no_version():
    assert version_or_none("unknown") is None and version_or_none("") is None
    assert version_or_none("0.1.0") == Version(0, 1, 0)


counts = st.integers(min_value=0, max_value=10**6)


@pytest.mark.property
@given(counts, counts, counts)
def test_printing_and_parsing_round_trip(major, minor, patch):
    version = Version(major, minor, patch)
    assert parse_version(str(version)) == version == parse_version(f"v{version}")


@pytest.mark.property
@given(st.tuples(counts, counts, counts), st.tuples(counts, counts, counts))
def test_the_order_is_the_order_of_the_numbers(a, b):
    assert (Version(*a) < Version(*b)) == (a < b)
    assert (Version(*a) == Version(*b)) == (a == b)


@pytest.mark.parametrize(
    ("current", "latest", "skipped", "offered"),
    [
        ("0.16.1", "0.17.0", "", True),
        ("0.16.1", "0.16.1", "", False),
        ("0.17.0", "0.16.1", "", False),
        ("0.16.1", "0.17.0", "0.17.0", False),
        ("0.16.1", "0.18.0", "0.17.0", True),
        ("0.16.1", "0.17.0", "0.18.0", False),
        ("0.16.1", "0.17.0", "garbage", True),
    ],
    ids=["newer", "equal", "older", "skipped", "newer than skipped", "older than skipped", "unreadable skip"],
)
def test_what_is_offered(current, latest, skipped, offered):
    release = rel(latest)
    assert (update_to_offer(parse_version(current), release, skipped) is release) is offered


def test_with_the_running_version_unknown_any_release_is_offered():
    release = rel("0.0.1")
    assert update_to_offer(None, release, "") is release
    assert update_to_offer(None, release, "0.0.1") is None


def test_a_release_installs_only_with_both_the_zip_and_its_checksum():
    assert rel("1.0.0", "z", "z.b3").installable
    assert not rel("1.0.0", "z").installable and not rel("1.0.0", None, "z.b3").installable
