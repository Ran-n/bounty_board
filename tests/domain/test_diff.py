#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:17.605160
Revised: 2026/11/02 08:41:09.413972
"""

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.diff import StoredPage, StoredRegional, diff_pages, diff_regionals
from bounty_board.domain.events import FieldChange
from tests.fakes import page, regional


def test_identical_regionals_are_unchanged():
    r = regional()
    d = diff_regionals([StoredRegional(1, r)], [r])
    assert d.added == [] and d.removed == [] and d.changed == [] and d.restored == []
    assert [m.key for m in d.matched] == [1]


def test_whitespace_and_case_do_not_break_identity():
    stored = regional(organizer="PPG Event Management ")
    d = diff_regionals([StoredRegional(1, stored)], [regional(organizer="ppg event  management")])
    assert d.added == [] and [m.key for m in d.matched] == [1]


def test_date_change_is_detected_on_same_organizer_and_venue():
    old, new = regional(date_text="November 28-29, 2026"), regional(date_text="December 5-6, 2026")
    d = diff_regionals([StoredRegional(7, old)], [new])
    assert d.added == [] and d.removed == []
    assert d.changed[0].key == 7
    assert d.changed[0].changes == (FieldChange("date_text", old.date_text, new.date_text),)


def test_venue_change_is_detected_on_same_organizer_and_date():
    old, new = regional(venue="Old Hall, Elx, Spain"), regional(venue="New Hall, Alicante, Spain")
    d = diff_regionals([StoredRegional(3, old)], [new])
    assert [c.field for c in d.changed[0].changes] == ["venue"]


def test_link_and_note_changes_are_reported():
    old = regional()
    new = regional(link="https://reg.test/2", note="Registration begins 2nd August")
    fields = [c.field for c in diff_regionals([StoredRegional(1, old)], [new]).changed[0].changes]
    assert fields == ["link", "registration_note"]


def test_new_and_removed():
    keep, gone, fresh = (
        regional(),
        regional(organizer="NoHEROES", venue="Munich"),
        regional(organizer="PECO", venue="Rungis"),
    )
    d = diff_regionals([StoredRegional(1, keep), StoredRegional(2, gone)], [keep, fresh])
    assert d.added == [fresh]
    assert d.removed == [2]


def test_both_date_and_venue_changed_counts_as_new_plus_removed():
    old = regional(date_text="November 28-29, 2026", venue="A, Spain")
    new = regional(date_text="December 5-6, 2026", venue="B, France")
    d = diff_regionals([StoredRegional(1, old)], [new])
    assert d.added == [new] and d.removed == [1]


def test_removed_event_that_returns_is_restored_not_new():
    r = regional()
    d = diff_regionals([StoredRegional(5, r, removed=True)], [r])
    assert d.added == [] and [m.key for m in d.restored] == [5]


def test_already_removed_events_are_not_removed_again():
    d = diff_regionals([StoredRegional(5, regional(), removed=True)], [])
    assert d.removed == []


def test_same_organizer_two_events_pair_one_to_one():
    london = regional(organizer="Organized Play Events", date_text="October 3-4, 2026", venue="London, UK")
    bristol = regional(organizer="Organized Play Events", date_text="November 21-22, 2026", venue="Bristol, UK")
    d = diff_regionals([StoredRegional(1, london), StoredRegional(2, bristol)], [bristol, london])
    assert sorted(m.key for m in d.matched) == [1, 2] and not d.changed


def test_pages_diff_added_changed_removed_restored():
    a, b, c, d_ = page("u/a"), page("u/b"), page("u/c"), page("u/d")
    stored = {
        a.url: StoredPage(a),
        b.url: StoredPage(b),
        c.url: StoredPage(c),
        d_.url: StoredPage(d_, removed=True),
    }
    renamed = page("u/b", title="New title")
    new = page("u/e")
    result = diff_pages(stored, {a.url: a, renamed.url: renamed, d_.url: d_, new.url: new})
    assert result.added == [new]
    assert result.removed == ["u/c"]
    assert [(m.key, [c.field for c in m.changes]) for m in result.changed] == [("u/b", ["title"])]
    assert [m.key for m in result.restored] == ["u/d"]


regional_strategy = st.builds(
    regional,
    organizer=st.sampled_from(["A", "B", "C"]),
    date_text=st.sampled_from(["May 1, 2026", "June 2, 2026"]),
    venue=st.sampled_from(["X", "Y"]),
)


@pytest.mark.property
@given(st.lists(regional_strategy, max_size=6), st.lists(regional_strategy, max_size=6))
def test_every_item_is_accounted_for_exactly_once(stored_items, scraped):
    stored = [StoredRegional(i, r) for i, r in enumerate(stored_items)]
    d = diff_regionals(stored, scraped)
    assert len(d.added) + len(d.matched) == len(scraped)
    assert len(d.removed) + len(d.matched) == len(stored)
    assert len({m.key for m in d.matched} | set(d.removed)) == len(stored)


@pytest.mark.property
@given(st.lists(regional_strategy, max_size=6))
def test_diff_against_itself_is_empty(items):
    d = diff_regionals([StoredRegional(i, r) for i, r in enumerate(items)], list(items))
    assert not d.added and not d.removed and not d.changed


LAST_YEAR = "November 28-29, 2025"


@pytest.mark.regression
def test_removed_event_of_a_past_edition_is_not_paired_with_the_new_one_at_the_same_venue():
    """Last year's event (marked removed) at the same organizer + venue was paired by tier 2: the new edition came
    out as a "back" alert with a date change instead of a new tournament."""
    old = StoredRegional(1, regional(date_text=LAST_YEAR), removed=True)
    d = diff_regionals([old], [regional()])
    assert d.matched == [] and d.restored == [] and d.removed == []
    assert d.added == [regional()]


def test_removed_event_with_a_later_or_overlapping_date_still_comes_back_with_a_date_change():
    old = StoredRegional(1, regional(date_text="November 28-29, 2026"), removed=True)
    d = diff_regionals([old], [regional(date_text="November 29 - December 1, 2026")])
    assert [m.key for m in d.restored] == [1] and d.added == []
    later = StoredRegional(2, regional(date_text="December 5-6, 2026"), removed=True)
    assert [m.key for m in diff_regionals([later], [regional()]).restored] == [2]


def test_removed_event_with_unreadable_dates_is_still_paired_by_tier_2():
    old = StoredRegional(1, regional(date_text="TBA"), removed=True)
    assert [m.key for m in diff_regionals([old], [regional()]).restored] == [1]


def test_live_event_of_a_past_date_still_pairs_as_a_date_move():
    old = StoredRegional(1, regional(date_text=LAST_YEAR))
    d = diff_regionals([old], [regional()])
    assert [m.key for m in d.changed] == [1] and d.added == []


def test_past_edition_is_skipped_but_a_live_candidate_in_the_same_bucket_is_used():
    gone = StoredRegional(1, regional(date_text=LAST_YEAR), removed=True)
    live = StoredRegional(2, regional(date_text="October 3-4, 2026"))
    d = diff_regionals([gone, live], [regional()])
    assert [m.key for m in d.matched] == [2] and d.added == [] and d.removed == []


def test_removed_event_with_the_same_date_and_a_new_venue_is_still_restored_by_tier_3():
    old = StoredRegional(1, regional(venue="Old Hall, Elx"), removed=True)
    d = diff_regionals([old], [regional()])
    assert [m.key for m in d.restored] == [1]


@pytest.mark.property
@given(st.lists(st.sampled_from(["November 28-29, 2025", "November 28-29, 2026", "TBA"]), max_size=4), st.booleans())
def test_every_scraped_event_is_matched_or_added_exactly_once(dates, removed):
    stored = [StoredRegional(i, regional(date_text=d), removed) for i, d in enumerate(dates)]
    scraped = [regional()]
    d = diff_regionals(stored, scraped)
    assert len(d.matched) + len(d.added) == 1
    assert len({m.key for m in d.matched}) == len(d.matched)
