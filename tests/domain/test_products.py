#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 14:51:28.198131
Revised: 2026/11/02 08:41:09.745121

Products: identity by link and title, renames, repeats, change records and
their display.
"""

import datetime as dt
from dataclasses import replace

from bounty_board import i18n
from bounty_board.domain.events import FieldChange
from bounty_board.domain.products import (
    PRODUCT_CATEGORIES,
    RELEASE_GRACE_DAYS,
    StoredProduct,
    category_label,
    diff_products,
    is_announcement,
    product_changes,
    release_alert_due,
    shown_value,
)
from tests.fakes import product

TODAY = dt.date(2026, 10, 9)
DECKS = "https://example.test/products/decks/st01-04.php"


def test_unknown_products_are_added():
    diff = diff_products([], [product(), product(link="https://example.test/products/eb05.html", title="EB-05")])
    assert [p.title for p in diff.added] == ["BOOSTER PACK -THE DOMINANCE OF GOD- [OP-18]", "EB-05"]
    assert diff.matched == [] and diff.removed == []


def test_same_link_and_title_is_the_same_product_with_its_changes():
    old = product()
    new = replace(old, release_date=dt.date(2026, 12, 4), price="USD $5.49 per pack")
    diff = diff_products([StoredProduct(3, old)], [new])
    assert diff.added == []
    (match,) = diff.matched
    assert match.key == 3 and match.value == new and not match.restored
    assert match.changes == (
        FieldChange("release_date", "2026-11-20", "2026-12-04"),
        FieldChange("price", "USD $4.99 per pack", "USD $5.49 per pack"),
    )


def test_unchanged_product_matches_without_changes():
    diff = diff_products([StoredProduct(1, product())], [product()])
    assert diff.changed == [] and len(diff.matched) == 1


def test_a_new_title_on_a_link_of_its_own_is_a_rename():
    old = product(title="BOOSTER PACK [OP-18]")
    diff = diff_products([StoredProduct(5, old)], [product()])
    assert diff.added == []
    assert diff.matched[0].key == 5
    assert diff.matched[0].changes == (FieldChange("title", "BOOSTER PACK [OP-18]", product().title),)


def test_a_new_title_on_a_shared_link_is_a_new_product():
    stored = [
        StoredProduct(1, product(link=DECKS, title="STARTER DECK -Straw Hat Crew- [ST-01]")),
        StoredProduct(2, product(link=DECKS, title="STARTER DECK -Worst Generation- [ST-02]")),
    ]
    fetched = [product(link=DECKS, title="STARTER DECK -Straw Hat Crew- [ST-01]"), product(link=DECKS, title="[ST-03]")]
    diff = diff_products(stored, fetched)
    assert [m.key for m in diff.matched] == [1]
    assert [p.title for p in diff.added] == ["[ST-03]"]


def test_two_new_titles_on_one_link_are_both_new_even_with_one_stored_left():
    stored = [StoredProduct(1, product(link=DECKS, title="old"))]
    diff = diff_products(stored, [product(link=DECKS, title="a"), product(link=DECKS, title="b")])
    assert diff.matched == [] and [p.title for p in diff.added] == ["a", "b"]


def test_a_product_listed_twice_counts_once():
    diff = diff_products([], [product(), product()])
    assert len(diff.added) == 1
    diff = diff_products([StoredProduct(1, product())], [product(), product()])
    assert len(diff.matched) == 1 and diff.added == []


def test_missing_products_are_never_removed():
    diff = diff_products([StoredProduct(1, product())], [])
    assert diff.removed == [] and diff.matched == [] and diff.added == []


def test_a_release_date_given_later_is_a_change():
    changes = product_changes(product(release_date=None), product())
    assert changes == (FieldChange("release_date", "", "2026-11-20"),)


def test_tags_and_picture_are_not_tracked_changes():
    changed = replace(product(), image="https://x.test/new.webp", tags=("PREMIUM BANDAI",))
    assert product_changes(product(), changed) == ()


def test_upcoming_means_after_today_or_undated():
    assert product(release_date=TODAY + dt.timedelta(days=1)).is_upcoming(TODAY)
    assert product(release_date=None).is_upcoming(TODAY)
    assert not product(release_date=TODAY).is_upcoming(TODAY)
    assert not product(release_date=TODAY - dt.timedelta(days=1)).is_upcoming(TODAY)


def test_shown_values_follow_the_language():
    assert shown_value("release_date", "2026-11-20") == "20 Nov 2026"
    assert shown_value("category", "boosters") == "Boosters"
    assert shown_value("price", "USD $4.99") == "USD $4.99"
    assert shown_value("release_date", "") == ""
    assert shown_value("release_date", "soon") == "soon"
    i18n.choose("es")
    assert shown_value("category", "decks") == "Barajas"


def test_categories_have_labels_and_new_ones_keep_the_site_name():
    assert [category_label(c) for c in PRODUCT_CATEGORIES] == ["Boosters", "Decks", "Other"]
    assert category_label("sleeves") == "sleeves"


def test_a_product_put_up_since_the_previous_read_is_news_even_if_out():
    previous = dt.date(2026, 10, 1)
    out = TODAY - dt.timedelta(days=30)
    assert is_announcement(product(release_date=out, listed_on=previous), previous, TODAY)
    assert is_announcement(product(release_date=out, listed_on=previous - dt.timedelta(days=1)), previous, TODAY)
    assert not is_announcement(product(release_date=None, listed_on=dt.date(2026, 8, 20)), previous, TODAY)


def test_without_a_listing_day_only_products_not_out_yet_are_news():
    previous = dt.date(2026, 10, 1)
    assert is_announcement(product(release_date=None), previous, TODAY)
    assert is_announcement(product(release_date=TODAY), previous, TODAY)
    assert not is_announcement(product(release_date=dt.date(2024, 3, 15)), previous, TODAY)


def test_the_listing_day_is_not_part_of_a_product_s_identity():
    assert product(listed_on=TODAY) == product()


RELEASE = dt.date(2026, 10, 10)


def test_the_release_day_alert_is_due_on_the_day_and_for_a_few_days_after():
    assert release_alert_due(RELEASE, RELEASE, RELEASE - dt.timedelta(days=5))
    assert release_alert_due(RELEASE, RELEASE + dt.timedelta(days=RELEASE_GRACE_DAYS), RELEASE)
    assert not release_alert_due(RELEASE, RELEASE + dt.timedelta(days=RELEASE_GRACE_DAYS + 1), RELEASE)
    assert not release_alert_due(RELEASE, RELEASE - dt.timedelta(days=1), RELEASE - dt.timedelta(days=5))


def test_a_product_first_listed_after_its_release_gets_no_catch_up():
    assert not release_alert_due(RELEASE, RELEASE + dt.timedelta(days=1), RELEASE + dt.timedelta(days=1))
