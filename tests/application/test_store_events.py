#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/06 11:06:26.471343
Revised: 2026/11/02 08:41:08.547895

Store events use case: searching around home, storing quietly what merely came
into range, alerting about what is new, changed, cancelled or gone, and the
clock-driven reminders and registration openings. Real database, fake TCG+.
"""

import datetime as dt

import pytest

from bounty_board import i18n
from bounty_board.application.players import Players
from bounty_board.application.ports.site import SourceError
from bounty_board.domain.alerts import AlertKind
from bounty_board.domain.pricing import Money
from tests.fakes import FAR, HOME, MADRID, TOWN, page, regional, store_event

LISTED_EARLY = dt.datetime(2026, 9, 1, tzinfo=dt.UTC)
"""Listed on TCG+ long before any search: only came into range."""


@pytest.fixture
def at_home(settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    return settings


def kinds(found):
    return [a.kind for a in found]


def first_sync(wired, *events):
    """The first search: stored without alerts."""
    wired.store_source.returns(*events)
    assert wired.stores.update().alerts == []


def test_turned_off_does_not_search(wired, at_home):
    at_home.update(lambda s: setattr(s.stores, "enabled", False))
    assert wired.stores.update().found == 0 and wired.store_source.searches == []


def test_without_home_does_not_search(wired):
    assert wired.stores.update().found == 0 and wired.store_source.searches == []


def test_searches_around_home_for_the_coming_weeks(wired, at_home, clock):
    wired.stores.update()
    centre, radius, first, last = wired.store_source.searches[0]
    assert (centre.latitude, centre.longitude) == (HOME.latitude, HOME.longitude) and radius == 25
    assert first == dt.date(2026, 10, 4) and last == dt.date(2026, 12, 3)


def test_search_failure_is_reported_and_nothing_changes(wired, at_home):
    wired.store_source.result = SourceError("api.bandai-tcg-plus.com: 403")
    update = wired.stores.update()
    assert (
        update.problem == "Store events: Couldn't reach TCG+. Check the internet connection and try again in a while."
        and update.alerts == []
    )
    assert wired.board.store_events() == []


def test_first_search_stores_quietly_and_drops_far_events(wired, at_home):
    wired.store_source.returns(store_event(1), store_event(2, where=FAR))
    update = wired.stores.update()
    assert update.alerts == [] and update.found == 1
    assert [v.event.id for v in wired.board.store_events()] == [1]


def test_newly_listed_event_alerts_one_that_came_into_range_does_not(wired, at_home, clock):
    first_sync(wired, store_event(1))
    clock.advance(hours=6)
    fresh, old = store_event(2, listed_at=clock.now - dt.timedelta(hours=1)), store_event(3, listed_at=LISTED_EARLY)
    wired.store_source.returns(store_event(1), fresh, old)
    found = wired.stores.update().alerts
    assert kinds(found) == [AlertKind.NEW_STORE_EVENT] and found[0].store_event_id == 2


def test_unknown_listing_time_counts_as_new(wired, at_home, clock):
    first_sync(wired, store_event(1))
    wired.store_source.returns(store_event(1), store_event(2))
    assert kinds(wired.stores.update().alerts) == [AlertKind.NEW_STORE_EVENT]


def test_only_favourites_and_events_within_the_alert_radius_alert(wired, at_home):
    first_sync(wired, store_event(1))
    near, town, liked = store_event(2), store_event(3, store_id=30, where=TOWN), store_event(4, store_id=40, where=TOWN)
    at_home.update(lambda s: setattr(s.stores, "favourite_stores", [40]))
    wired.store_source.returns(store_event(1), near, town, liked)
    assert [a.store_event_id for a in wired.stores.update().alerts] == [2, 4]


def test_only_the_store_event_types_picked_alert(wired, at_home):
    first_sync(wired, store_event(1))
    at_home.update(
        lambda s: (setattr(s.stores, "alert_kinds", ["Pre-release"]), setattr(s.stores, "favourite_stores", [7]))
    )
    wired.store_source.returns(store_event(1), store_event(2), store_event(3, series="OP-13 Pre-release Event"))
    assert [a.store_event_id for a in wired.stores.update().alerts] == [3]


def test_store_event_types_turned_off_send_no_change_or_removal_alerts(wired, at_home):
    first_sync(wired, store_event(1), store_event(2))
    at_home.update(lambda s: setattr(s.stores, "alert_kinds", []))
    wired.store_source.returns(store_event(1, fee=Money(800, "EUR")))
    assert wired.stores.update().alerts == []


def test_store_event_types_turned_off_send_no_reminders(wired, at_home):
    at_home.update(lambda s: setattr(s.stores, "remind_days_before", 7))
    first_sync(wired, store_event(1), store_event(2, series="Pirates Party 2026 Vol.3"))
    at_home.update(lambda s: setattr(s.stores, "alert_kinds", ["Pirates Party"]))
    assert [a.store_event_id for a in wired.stores.due()] == [2]


def test_new_store_event_alerts_can_be_turned_off(wired, at_home):
    first_sync(wired, store_event(1))
    at_home.update(lambda s: setattr(s.alerts, "new_store_events", False))
    wired.store_source.returns(store_event(1), store_event(2))
    assert wired.stores.update().alerts == []


def test_changes_alert_and_follow_the_changes_switch(wired, at_home):
    first_sync(wired, store_event(1))
    wired.store_source.returns(store_event(1, fee=Money(800, "EUR")))
    (alert,) = wired.stores.update().alerts
    assert alert.kind is AlertKind.STORE_EVENT_CHANGED and "Entry fee: €5 → €8" in alert.detail
    at_home.update(lambda s: setattr(s.alerts, "changes", False))
    wired.store_source.returns(store_event(1, fee=Money(900, "EUR")))
    assert wired.stores.update().alerts == []


def test_cancellation_follows_the_removals_switch(wired, at_home):
    first_sync(wired, store_event(1), store_event(2))
    at_home.update(lambda s: setattr(s.alerts, "changes", False))
    wired.store_source.returns(store_event(1, cancelled=True), store_event(2))
    assert kinds(wired.stores.update().alerts) == [AlertKind.STORE_EVENT_CANCELLED]
    at_home.update(lambda s: setattr(s.alerts, "removals", False))
    wired.store_source.returns(store_event(1, cancelled=True), store_event(2, cancelled=True))
    assert wired.stores.update().alerts == []


def test_an_upcoming_event_that_vanishes_is_removed(wired, at_home):
    first_sync(wired, store_event(1), store_event(2))
    wired.store_source.returns(store_event(1))
    (alert,) = wired.stores.update().alerts
    assert alert.kind is AlertKind.STORE_EVENT_REMOVED and alert.store_event_id == 2
    assert next(v for v in wired.board.store_events() if v.event.id == 2).removed_at is not None


def test_a_started_event_that_vanishes_is_not_removed(wired, at_home, clock):
    first_sync(wired, store_event(1))
    clock.now = dt.datetime(2026, 10, 10, 18, tzinfo=MADRID)
    wired.store_source.returns()
    assert wired.stores.update().alerts == []
    assert wired.board.store_events()[0].removed_at is None


def test_an_incomplete_search_removes_nothing_and_says_so(wired, at_home):
    first_sync(wired, store_event(1), store_event(2))
    wired.store_source.returns(store_event(1), complete=False)
    update = wired.stores.update()
    assert update.alerts == [] and "too many results" in update.problem


@pytest.mark.regression
def test_an_incomplete_search_says_so_in_the_language_in_use(wired, at_home):
    """The problem was a fixed English sentence, shown as is in the header in every language."""
    first_sync(wired, store_event(1), store_event(2))
    wired.store_source.returns(store_event(1), complete=False)
    i18n.choose("es")
    assert wired.stores.update().problem == "Eventos de tienda: demasiados resultados, se omitieron algunos"


def test_events_outside_a_smaller_radius_are_neither_shown_nor_removed(wired, at_home):
    first_sync(wired, store_event(1), store_event(2, where=TOWN))
    at_home.update(lambda s: setattr(s.stores, "radius_km", 10))
    wired.store_source.returns(store_event(1))
    assert wired.stores.update().alerts == []
    assert [v.event.id for v in wired.board.store_events()] == [1]


def test_a_wider_radius_on_the_stores_tab_is_searched_and_listed(wired, at_home):
    at_home.update(lambda s: setattr(s.view.stores, "radius_km", 150))
    wired.store_source.returns(store_event(1), store_event(2, where=FAR))
    wired.stores.update()
    assert wired.store_source.searches[-1][1] == 150
    assert [v.event.id for v in wired.board.store_events()] == [1, 2]
    assert [v.event.id for v in wired.board.store_events(25)] == [1]  # what the slider shows while it moves


def test_a_narrower_radius_on_the_stores_tab_lists_less_but_searches_the_whole_area(wired, at_home):
    first_sync(wired, store_event(1), store_event(2, where=TOWN))
    at_home.update(lambda s: setattr(s.view.stores, "radius_km", 10))
    wired.store_source.returns(store_event(1), store_event(2, where=TOWN))
    wired.stores.update()
    assert wired.store_source.searches[-1][1] == 25
    assert [v.event.id for v in wired.board.store_events()] == [1]


def test_covers_says_whether_the_last_search_reached_a_radius_around_this_home(wired, at_home):
    assert not wired.stores.covers(10)  # nothing searched yet this run
    wired.store_source.returns(store_event(1))
    wired.stores.update()
    assert wired.stores.covers(10) and wired.stores.covers(25) and not wired.stores.covers(26)
    at_home.update(lambda s: setattr(s.home, "latitude", 43.0))
    assert not wired.stores.covers(10)  # a new home: nothing searched around it yet


def test_a_failed_search_covers_nothing(wired, at_home):
    wired.store_source.result = SourceError("TCG+ down")
    wired.stores.update()
    assert not wired.stores.covers(1)


def test_reminder_is_sent_once_per_start_time(wired, at_home, clock):
    at_home.update(lambda s: setattr(s.stores, "remind_days_before", 7))
    first_sync(wired, store_event(1))
    (reminder,) = wired.stores.due()
    assert reminder.kind is AlertKind.STORE_REMINDER and "in 6d" in reminder.headline
    wired.dispatcher.dispatch([reminder])
    assert wired.stores.due() == []
    clock.advance(minutes=5)
    wired.store_source.returns(store_event(1, starts_at=dt.datetime(2026, 10, 11, 17, tzinfo=MADRID)))
    wired.stores.update()
    assert kinds(wired.stores.due()) == [AlertKind.STORE_REMINDER]


def test_no_reminder_too_early_or_when_turned_off(wired, at_home):
    first_sync(wired, store_event(1))
    assert wired.stores.due() == []  # 6 days ahead, default reminder 1 day before
    at_home.update(lambda s: (setattr(s.stores, "remind_days_before", 7), setattr(s.alerts, "reminders", False)))
    assert wired.stores.due() == []


def test_entered_only_reminds_just_the_events_a_signed_in_player_is_entered_in(wired, at_home, uow, clock):
    at_home.update(
        lambda s: (setattr(s.stores, "remind_days_before", 7), setattr(s.alerts, "reminders_entered_only", True))
    )
    first_sync(wired, store_event(1), store_event(2))
    assert wired.stores.due() == []  # nobody signed in: no entries known
    wired.tcg_plus.entries = {"bnid-1": {2}}
    wired.entries.sign_in_with_token(Players(uow, clock).add().id, "token-1")
    assert [a.store_event_id for a in wired.stores.due()] == [2]


def test_registration_opening_alert_inside_its_window_only(wired, at_home, clock):
    opens = clock.now + dt.timedelta(minutes=20)
    first_sync(wired, store_event(1, opens_at=opens))
    (alert,) = wired.stores.due()
    assert alert.kind is AlertKind.STORE_REGISTRATION_OPENING
    wired.dispatcher.dispatch([alert])
    assert wired.stores.due() == []
    clock.advance(hours=13)
    assert wired.stores.due() == []


def test_no_timed_alerts_for_cancelled_removed_far_or_disabled(wired, at_home, clock):
    at_home.update(lambda s: setattr(s.stores, "remind_days_before", 7))
    first_sync(wired, store_event(1, cancelled=True), store_event(2), store_event(3, store_id=30, where=TOWN))
    wired.store_source.returns(store_event(1, cancelled=True), store_event(3, store_id=30, where=TOWN))
    wired.stores.update()
    assert wired.stores.due() == []
    at_home.update(lambda s: setattr(s.stores, "favourite_stores", [30]))
    assert [a.store_event_id for a in wired.stores.due()] == [3]
    at_home.update(lambda s: setattr(s.stores, "enabled", False))
    assert wired.stores.due() == []


def test_toggle_favourite(wired, at_home):
    assert wired.stores.toggle_favourite(7) is True
    assert at_home.current.stores.favourite_stores == [7]
    assert wired.stores.toggle_favourite(7) is False
    assert at_home.current.stores.favourite_stores == []


def test_board_marks_favourites_and_measures_distance(wired, at_home):
    first_sync(wired, store_event(1), store_event(2, store_id=30, where=TOWN))
    wired.stores.toggle_favourite(30)
    views = {v.event.id: v for v in wired.board.store_events()}
    assert not views[1].favourite and views[2].favourite
    assert views[1].distance_km == pytest.approx(1.3, abs=0.1) and views[2].distance_km == pytest.approx(22, abs=1)
    assert wired.board.store_names() == {7: "Dragon Cards", 30: "Dragon Cards"}


def test_site_check_sends_store_alerts_with_the_rest_and_counts_them(wired, at_home):
    wired.source.pages = [page()]
    wired.source.regionals = {page().url: [regional()]}
    wired.store_source.returns(store_event(1))
    wired.check.run()  # first run: summary only
    wired.store_source.returns(store_event(1), store_event(2))
    report = wired.check.run()
    assert report.outcome.store_events_found == 2
    assert any(a.startswith("NEW STORE EVENT") for a in wired.notifier.sent[-1].headlines)


def test_store_alerts_still_go_out_when_the_official_site_is_down(wired, at_home):
    wired.source.pages = [page()]
    wired.check.run()
    wired.store_source.returns(store_event(1))
    wired.check.run()  # store baseline
    wired.store_source.returns(store_event(1), store_event(2))
    wired.source.pages = SourceError("site down")
    report = wired.check.run()
    assert not report.outcome.ok and report.outcome.store_events_found == 2
    assert wired.notifier.sent[-1].headlines[0].startswith("NEW STORE EVENT")


def test_store_search_problem_is_noted_on_a_good_run(wired, at_home):
    wired.source.pages = [page()]
    wired.store_source.result = SourceError("403")
    report = wired.check.run()
    assert (
        report.outcome.ok
        and "Store events: Couldn't reach TCG+. Check the internet connection and try again in a while."
        in report.outcome.error
    )


def test_timed_alerts_include_store_reminders(wired, at_home):
    at_home.update(lambda s: setattr(s.stores, "remind_days_before", 7))
    first_sync(wired, store_event(1))
    assert kinds(wired.timed.due()) == [AlertKind.STORE_REMINDER]


def test_store_alerts_found_before_the_first_good_site_check_are_not_lost(wired, at_home):
    wired.source.pages = SourceError("site down")
    wired.store_source.returns(store_event(1))
    wired.check.run()  # site never read yet; store baseline
    wired.source.pages = [page()]
    wired.store_source.returns(store_event(1), store_event(2))
    report = wired.check.run()
    assert report.first_run and report.outcome.alerts == 2
    headlines = [m.headlines[0] for m in wired.notifier.sent]
    assert headlines[-2].startswith("NEW STORE EVENT") and headlines[-1].startswith("Watching")


@pytest.mark.regression
def test_a_cut_short_search_does_not_cover_the_radius_it_searched(wired, at_home):
    """The Stores tab was told a widened radius was covered after a search that stopped early, so it never asked
    again, while the same search was already reported as incomplete."""
    wired.store_source.returns(store_event(1), complete=False)
    assert "too many results" in wired.stores.update().problem
    assert not wired.stores.covers(10) and not wired.stores.covers(25)


def test_a_complete_search_after_a_cut_short_one_covers_the_radius(wired, at_home):
    wired.store_source.returns(store_event(1), complete=False)
    wired.stores.update()
    wired.store_source.returns(store_event(1))
    wired.stores.update()
    assert wired.stores.covers(25)


def test_a_cut_short_search_keeps_what_an_earlier_complete_one_covered(wired, at_home):
    first_sync(wired, store_event(1))
    at_home.update(lambda s: setattr(s.stores, "radius_km", 50))
    wired.store_source.returns(store_event(1), complete=False)
    wired.stores.update()
    assert wired.stores.covers(25) and not wired.stores.covers(50)


def test_a_cut_short_search_is_logged(wired, at_home, caplog):
    wired.store_source.returns(store_event(1), complete=False)
    with caplog.at_level("WARNING", logger="bounty_board.application.store_events"):
        wired.stores.update()
    assert "cut short" in caplog.text


@pytest.mark.regression
def test_a_registration_opening_is_the_same_moment_in_whatever_zone_it_comes(wired, at_home):
    """The opening's change line showed the wall time of the zone it arrived in while the alert showed this PC's
    time, so the same moment in another zone read as a change."""
    opens = dt.datetime(2026, 10, 8, 9, 0, tzinfo=dt.UTC)
    first_sync(wired, store_event(1, opens_at=opens))
    wired.store_source.returns(store_event(1, opens_at=opens.astimezone(MADRID)))
    assert wired.stores.update().alerts == []
