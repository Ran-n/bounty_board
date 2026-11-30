#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 12:47:18.977185
Revised: 2026/11/15 00:18:32.684217

All events tab: both orders (soon to happen in dated groups, recently published), the level chips, and
the order and levels remembered between runs.
"""

import pytest

from bounty_board.ui.views.chip_filter import ALL
from bounty_board.ui.views.events import EventsView
from tests.fakes import page
from tests.ui.conftest import texts

pytestmark = pytest.mark.ui

# The test clock starts on 2026-10-04.
STORE = page("https://example.test/events/store.html", "Store Tournament Vol. 4", "Tournament", "October 1 – 31, 2026")
SHOP = page(
    "https://example.test/events/shop.html", "Pirates League Official Shop", "Official Shop Only", "Sep – Nov, 2026"
)
CUP = page("https://example.test/events/cup.html", "Treasure Cup December 2026", "Tournament", "December 2026 onwards")
FINALS = page("https://example.test/events/finals.html", "Finals Season 2", "Tournament", "January 2027")
OLD = page("https://example.test/events/old.html", "Treasure Cup August 2026", "Tournament", "August 2026")
TBA = page("https://example.test/events/tba.html", "Spiel Essen", "Convention Event", "To be announced")


@pytest.fixture
def listed(wired):
    wired.source.pages = [STORE, SHOP, CUP, FINALS, OLD, TBA]
    wired.check.run()
    return wired


def _groups(view, today) -> list[tuple[str, list[str]]]:
    return [(title, [p.page.title for p in group]) for title, group in view.visible(today) if group]


def test_soon_to_happen_groups_by_date(fake_page, services, listed, clock):
    view = EventsView(fake_page, services)
    view.refresh()
    assert _groups(view, clock().date()) == [
        ("Coming up", ["Treasure Cup December 2026", "Finals Season 2"]),
        ("On now", ["Store Tournament Vol. 4", "Pirates League Official Shop"]),
        ("Over", ["Treasure Cup August 2026"]),
        ("No date", ["Spiel Essen"]),
    ]
    assert {"COMING UP · 2", "ON NOW · 2", "OVER · 1", "NO DATE · 1"} <= set(texts(view.control))


def test_recently_published_puts_the_newest_first_seen_first(fake_page, services, listed, clock):
    added = page("https://example.test/events/new.html", "Store Championship", "Tournament", "November 2026")
    clock.advance(days=1)
    listed.source.pages = [*listed.source.pages, added]
    listed.check.run()
    view = EventsView(fake_page, services)
    view.refresh()
    view._order.switch()
    groups = _groups(view, clock().date())
    assert [title for title, _ in groups] == ["Recently published"]
    # Then the rest, first seen together, in the order the site lists them.
    assert groups[0][1] == ["Store Championship", *(p.title for p in (STORE, SHOP, CUP, FINALS, OLD, TBA))]
    assert services.settings.current.view.events.order == "published"


def test_removed_pages_come_last_in_their_own_group(fake_page, services, listed, clock):
    clock.advance(hours=1)
    listed.source.pages = [STORE, SHOP, CUP, FINALS, TBA]
    listed.check.run()
    view = EventsView(fake_page, services)
    view.refresh()
    view._removed.value = True
    view._removed.on_change(None)
    assert _groups(view, clock().date())[-1] == ("Removed", ["Treasure Cup August 2026"])


def test_level_chips_offer_the_levels_present_and_narrow_the_list(fake_page, services, listed, clock):
    view = EventsView(fake_page, services)
    view.refresh()
    assert [chip.label for chip in view._levels.control.controls] == [
        "All",
        "Local store",
        "Official Shop",
        "Regional",
        "Major",
        "Convention",
    ]
    view._levels.toggle(ALL)  # none
    view._levels.toggle("store")
    assert _groups(view, clock().date()) == [("On now", ["Store Tournament Vol. 4"])]
    assert services.settings.current.view.events.levels == ["store"]
    view._levels.toggle("regional")
    shown = [title for _, group in _groups(view, clock().date()) for title in group]
    assert shown == ["Treasure Cup December 2026", "Store Tournament Vol. 4", "Treasure Cup August 2026"]


def test_order_and_levels_are_restored(fake_page, services, listed, clock):
    view = EventsView(fake_page, services)
    view.refresh()
    view._order.switch()
    view._levels.toggle(ALL)
    view._levels.toggle("major")
    again = EventsView(fake_page, services)
    again.refresh()
    assert again._order.order == "published" and again._order.control.content == "Recently published"
    assert again._order.control.tooltip == "Click to order by: Soon to happen"
    assert _groups(again, clock().date()) == [("Recently published", ["Finals Season 2"])]


def test_no_level_picked_says_nothing_matches(fake_page, services, listed):
    view = EventsView(fake_page, services)
    view.refresh()
    view._levels.toggle(ALL)
    assert "No events match." in texts(view.control)


def _badge_texts(view, today, title) -> list[str]:
    tracked = next(p for _, group in view.visible(today) for p in group if p.page.title == title)
    return texts(view._card(tracked, view._s.board.now()))


def test_a_card_shows_new_and_changed_only_while_they_are_recent(fake_page, services, listed, clock):
    view = EventsView(fake_page, services)
    view.refresh()
    assert "NEW" in _badge_texts(view, clock().date(), STORE.title)
    clock.advance(days=30)  # long past the "recent" window: neither badge any more
    badges = _badge_texts(view, clock().date(), STORE.title)
    assert "NEW" not in badges and "CHANGED" not in badges


def test_a_card_shows_changed_after_a_page_changed(fake_page, services, listed, clock):
    clock.advance(days=1)
    moved = page(STORE.url, STORE.title, "Tournament", "October 1 – 15, 2026")
    listed.source.pages = [moved, SHOP, CUP, FINALS, OLD, TBA]
    listed.check.run()
    view = EventsView(fake_page, services)
    view.refresh()
    assert "CHANGED" in _badge_texts(view, clock().date(), STORE.title)
