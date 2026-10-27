#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 12:51:49.601094
Revised: 2026/10/19 13:31:34.162224

A store event's TCG+ page: places left, and the open details saved with
the Stores tab's view.
"""

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.preferences import from_dict, to_dict
from tests.fakes import store_event_details


@pytest.mark.parametrize(
    ("applicants", "capacity", "full", "lottery", "left"),
    [
        (5, 16, False, False, 11),
        (16, 16, False, False, 0),
        (20, 16, False, False, 0),
        (3, 16, True, False, 0),
        (3, None, False, False, None),
        (3, 16, False, True, None),
    ],
)
def test_places_left(applicants, capacity, full, lottery, left):
    d = store_event_details(applicants=applicants, capacity=capacity, full=full, lottery=lottery)
    assert d.places_left == left


@pytest.mark.property
@given(st.integers(0, 500), st.integers(1, 500), st.booleans())
def test_places_left_is_never_negative_nor_more_than_capacity(applicants, capacity, full):
    left = store_event_details(applicants=applicants, capacity=capacity, full=full).places_left
    assert left is not None and 0 <= left <= capacity
    assert left == 0 or not full


def test_open_details_round_trip_and_default_to_none():
    data = to_dict(from_dict({"view": {"stores": {"open_details": [101, 102], "more_details": [102]}}}))
    assert data["view"]["stores"]["open_details"] == [101, 102]
    assert data["view"]["stores"]["more_details"] == [102]
    empty = to_dict(from_dict({}))["view"]["stores"]
    assert empty["open_details"] == empty["more_details"] == []
