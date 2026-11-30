#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:30.043161
Revised: 2026/11/15 00:18:15.990277

Geocoding, notification setup, start at logon and the scheduler.
"""

import datetime as dt
import logging
import threading
import time

import pytest

from bounty_board.application.clock import utc_now
from bounty_board.application.notification_setup import NotificationSetup
from bounty_board.application.players import Players
from bounty_board.application.ports.geocoding import GeocodeError
from bounty_board.application.ports.notify import NotifyError
from bounty_board.application.ports.settings import SMTP_PASSWORD, TELEGRAM_TOKEN
from bounty_board.application.ports.site import SourceError
from bounty_board.application.startup import StartAtLogon
from bounty_board.domain.geo import Coordinates, Place
from tests.fakes import HOME, REG_URL, FakeAutostart, FakeChatFinder, FakeVault, page, product, regional, store_event


def seed(wired, *regionals):
    wired.source.pages = [page()]
    wired.source.regionals = {REG_URL: list(regionals)}
    wired.check.run()


# ---------------------------------------------------------------- geocoding


def test_fill_missing_caches_hits_and_misses(wired, uow):
    seed(wired, regional(venue="Elx, Spain"), regional(organizer="B", venue="Nowhere"))
    wired.geocoder.places = {"Elx, Spain": (38.26, -0.70)}
    assert wired.geocoding.missing() == ["Elx, Spain", "Nowhere"]
    assert wired.geocoding.fill_missing(threading.Event()) == 2
    with uow() as u:
        assert u.venues.known() == {"Elx, Spain": Coordinates(38.26, -0.70), "Nowhere": None}
    assert wired.geocoding.missing() == []


def test_fill_missing_keeps_the_country_and_asks_again_for_venues_looked_up_before_countries(wired, uow, clock):
    seed(wired, regional(venue="Elx, Spain"), regional(organizer="B", venue="Old, Spain"))
    with uow() as u:
        u.venues.put("Old, Spain", Place(Coordinates(1, 2)), clock())
    from sqlalchemy import text

    with uow() as u:  # a row cached before countries were kept
        u.venues._s.execute(text("UPDATE venue_location SET country = NULL"))
    wired.geocoder.places = {"Elx, Spain": (38.26, -0.70, "ES"), "Old, Spain": (1, 2, "ES")}
    assert wired.geocoding.missing() == ["Elx, Spain", "Old, Spain"]
    assert wired.geocoding.fill_missing(threading.Event()) == 2
    with uow() as u:
        assert u.venues.countries() == {"Elx, Spain": "ES", "Old, Spain": "ES"}
    assert wired.geocoding.missing() == []


def test_fill_missing_stops_on_service_error_without_caching(wired):
    seed(wired, regional(venue="Elx, Spain"))
    wired.geocoder.error = GeocodeError("429")
    assert wired.geocoding.fill_missing(threading.Event()) == 0
    assert wired.geocoding.missing() == ["Elx, Spain"]


def test_fill_missing_honours_stop(wired):
    seed(wired, regional(venue="Elx, Spain"))
    stop = threading.Event()
    stop.set()
    assert wired.geocoding.fill_missing(stop) == 0


def test_home_set_and_clear(wired, settings):
    wired.geocoder.places = {"Vigo, Spain": (42.24, -8.72)}
    assert wired.geocoding.set_home("Vigo, Spain") == Coordinates(42.24, -8.72)
    assert settings.current.home.label == "Vigo, Spain" and settings.current.home.is_set
    assert wired.geocoding.set_home("Atlantis") is None and settings.current.home.label == "Vigo, Spain"
    wired.geocoding.clear_home()
    assert not settings.current.home.is_set


def test_home_picked_on_the_map(wired, settings):
    wired.geocoding.set_home_at(Coordinates(42.24061, -8.72071))
    home = settings.current.home
    assert (home.latitude, home.longitude) == (42.24061, -8.72071)
    assert home.label == "Map point 42.2406; -8.7207" and wired.geocoder.queries == []


# ---------------------------------------------------------------- notification setup


def test_notification_setup(wired, settings):
    vault = FakeVault()
    setup = NotificationSetup(wired.dispatcher, vault, FakeChatFinder("77"))
    assert setup.smtp_password() == ""
    setup.save_smtp_password("pw")
    setup.save_telegram_token("tok")
    assert vault.values == {SMTP_PASSWORD: "pw", TELEGRAM_TOKEN: "tok"}
    assert (setup.smtp_password(), setup.telegram_token()) == ("pw", "tok")
    assert setup.find_telegram_chat() == "77" and settings.current.telegram.chat_id == ""  # the field saves it
    assert setup.send_test().deliveries[0].ok and wired.notifier.sent[-1].title.endswith("it works!")


def test_a_player_test_goes_through_the_dispatcher(wired, uow, clock):
    ana = Players(uow, clock).add()
    setup = NotificationSetup(wired.dispatcher, FakeVault(), FakeChatFinder(""))
    assert setup.send_player_test(ana.id).deliveries == ()  # no contact switched on


def test_find_chat_none_or_error(wired):
    assert NotificationSetup(wired.dispatcher, FakeVault(), FakeChatFinder("")).find_telegram_chat() == ""
    with pytest.raises(NotifyError):
        NotificationSetup(wired.dispatcher, FakeVault(), FakeChatFinder(error=NotifyError("x"))).find_telegram_chat()


# ---------------------------------------------------------------- start at logon


def test_start_at_logon_set_and_sync(settings):
    auto = FakeAutostart()
    startup = StartAtLogon(auto, settings)
    startup.set(True)
    assert auto.enabled and settings.current.start_at_logon
    auto.enabled = False  # entry removed or stale
    startup.sync()
    assert auto.calls[-1] == "enable"
    startup.set(False)
    startup.sync()
    assert not auto.enabled and auto.calls == ["enable", "enable", "disable"]


def test_sync_removes_a_stale_entry_while_the_setting_is_off(settings):
    auto = FakeAutostart()
    auto.enabled = True
    StartAtLogon(auto, settings).sync()
    assert not auto.enabled and auto.calls == ["disable"]


def test_utc_now_is_the_current_moment_in_utc():
    before = dt.datetime.now(dt.UTC)
    assert before <= utc_now() <= dt.datetime.now(dt.UTC) and utc_now().utcoffset() == dt.timedelta(0)


# ---------------------------------------------------------------- scheduler


def test_check_due_rules(wired, clock, settings):
    assert wired.scheduler.check_due()
    seed(wired, regional())
    assert not wired.scheduler.check_due()
    clock.advance(hours=23)
    assert not wired.scheduler.check_due()
    clock.advance(hours=1)
    assert wired.scheduler.check_due()
    wired.source.pages = SourceError("offline")
    wired.check.run()
    clock.advance(minutes=10)
    assert not wired.scheduler.check_due()
    clock.advance(minutes=6)
    assert wired.scheduler.check_due()


def test_run_once_checks_then_sends_timed_alerts(wired, clock):
    wired.source.pages = [page()]
    wired.source.regionals = {REG_URL: [regional()]}
    events = []
    wired.scheduler.subscribe(lambda: events.append("changed"))
    wired.scheduler.run_once()
    assert wired.board.last_run() is not None and events
    clock.now = clock.now.replace(month=11, day=20)
    wired.scheduler.run_once()  # interval has passed: checks again, and the check adds the due reminder
    assert any(n.kind == "reminder" for n in wired.board.notifications())


def test_trigger_forces_a_check(wired):
    seed(wired, regional())
    wired.scheduler.trigger_check()
    wired.scheduler.run_once()
    assert wired.board.last_run().id == 2


def test_trigger_stores_check_searches_store_events_on_their_own(wired, settings, clock):
    seed(wired, regional())
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(store_event(1))
    wired.stores.update()  # stored quietly
    wired.store_source.returns(store_event(1), store_event(2, listed_at=clock.now))
    wired.scheduler.trigger_stores_check()
    assert wired.scheduler.checking_stores  # shown at once, before the worker wakes
    wired.scheduler.run_once()
    assert len(wired.store_source.searches) == 2 and not wired.scheduler.checking_stores
    assert wired.board.last_run().id == 1  # no site check
    assert [v.event.id for v in wired.board.store_events()] == [1, 2]
    assert "new_store_event" in [n.kind for n in wired.board.notifications()]  # its alert went out


def test_a_failed_store_search_on_its_own_shows_in_the_header(wired, settings):
    seed(wired, regional())
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.result = SourceError("TCG+ down")
    wired.scheduler.trigger_stores_check()
    wired.scheduler.run_once()
    assert (
        wired.scheduler.last_error
        == "Store events: Couldn't reach TCG+. Check the internet connection and try again in a while."
    )
    assert not wired.scheduler.checking_stores


def test_a_full_check_serves_a_requested_store_search(wired, settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.scheduler.trigger_stores_check()
    wired.scheduler.trigger_check()
    wired.scheduler.run_once()
    wired.scheduler.run_once()
    assert len(wired.store_source.searches) == 1 and not wired.scheduler.checking_stores


def test_thread_starts_and_stops_cleanly(wired):
    wired.source.pages = [page()]
    done = threading.Event()
    wired.scheduler.subscribe(done.set)
    wired.scheduler.start()
    assert done.wait(5)
    wired.scheduler.stop(timeout=5)
    assert not wired.scheduler.checking


def test_loop_survives_and_reports_unexpected_errors(wired):
    calls = []

    def boom():
        calls.append(1)
        raise RuntimeError("db locked")

    wired.scheduler.run_once = boom
    reported = threading.Event()
    wired.scheduler.subscribe(reported.set)
    wired.scheduler.start()
    assert reported.wait(5)
    wired.scheduler.stop(timeout=5)
    assert wired.scheduler.last_error == "Something went wrong inside the app. The details are in the log."
    assert len(calls) >= 1


def test_background_lookups_locate_venues_then_read_ticket_pages(wired):
    seed(wired, regional(venue="Porto, Portugal", link="https://t.test/porto"))
    wired.geocoder.places = {"Porto, Portugal": (41.15, -8.61)}
    wired.ticket_pages.pages = {"https://t.test/porto": "Regional ticket €38"}
    changed = threading.Event()
    wired.scheduler.subscribe(changed.set)
    wired.scheduler._start_lookups()
    wired.scheduler._lookup_thread.join(timeout=5)
    [v] = wired.board.regionals()
    assert v.coordinates == Coordinates(41.15, -8.61) and v.price.money.label() == "€38" and changed.is_set()


def test_a_failing_lookup_does_not_stop_the_next_one(wired, monkeypatch):
    seed(wired, regional(link="https://t.test/a"))
    wired.ticket_pages.pages = {"https://t.test/a": "Price €30"}

    def broken(stop):
        raise RuntimeError("geocoder exploded")

    monkeypatch.setattr(wired.geocoding, "fill_missing", broken)
    wired.scheduler._start_lookups()
    wired.scheduler._lookup_thread.join(timeout=5)
    [v] = wired.board.regionals()
    assert v.price.money.label() == "€30"


def test_wait_for_lookups_returns_true_once_they_finish(wired):
    seed(wired, regional(link="https://t.test/a"))
    wired.ticket_pages.pages = {"https://t.test/a": "Price €30"}
    wired.scheduler._start_lookups()
    assert wired.scheduler.wait_for_lookups(5)
    assert wired.board.regionals()[0].price.money.label() == "€30"  # finished before returning


def test_wait_for_lookups_without_a_thread_is_true(wired):
    assert wired.scheduler.wait_for_lookups(0)


def test_wait_for_lookups_times_out_on_a_hung_lookup(wired, monkeypatch):
    release, entered = threading.Event(), threading.Event()

    def hung(stop):
        entered.set()
        release.wait(5)

    monkeypatch.setattr(wired.geocoding, "fill_missing", hung)
    wired.scheduler._start_lookups()
    try:
        assert entered.wait(5)
        assert not wired.scheduler.wait_for_lookups(0.05)
    finally:
        release.set()
    assert wired.scheduler.wait_for_lookups(5)


def test_start_checks_at_once_when_regionals_have_no_prizes(wired, uow):
    seed(wired, regional())
    with uow() as u:
        u.prizes.replace(REG_URL, ())  # as after upgrading from a version without prizes
    assert wired.scheduler._missing_prizes()
    stored = threading.Event()
    wired.scheduler.subscribe(lambda: stored.set() if wired.board.regionals()[0].prizes else None)
    wired.scheduler.start()
    try:
        assert stored.wait(timeout=5)  # the forced check stored them
    finally:
        wired.scheduler.stop(timeout=5)


def test_start_does_not_force_a_check_when_prizes_are_stored(wired):
    seed(wired, regional())
    assert not wired.scheduler._missing_prizes()
    assert not wired.scheduler._force_check


def test_a_page_without_a_prize_table_does_not_force_a_check_at_every_start(wired):
    fest = "https://example.test/events/treasure-fest.html"
    wired.source.pages = [page(), page(fest, title="Fest London")]
    wired.source.regionals = {REG_URL: [regional()], fest: [regional(organizer="Fest", page_url=fest)]}
    wired.source.prizes = {fest: ()}  # festival pages list a venue but no prizes
    wired.check.run()
    assert {v.regional.page_url for v in wired.board.regionals() if not v.prizes} == {fest}
    assert not wired.scheduler._missing_prizes()


def test_start_checks_at_once_when_the_product_list_was_never_read(wired):
    seed(wired, regional())  # a check from before products were read: none stored
    assert wired.scheduler._products_never_read()
    wired.product_source.result = [product()]
    stored = threading.Event()
    wired.scheduler.subscribe(lambda: stored.set() if wired.products.listing() else None)
    wired.scheduler.start()
    try:
        assert stored.wait(timeout=5)  # the forced check read the list
    finally:
        wired.scheduler.stop(timeout=5)


def test_no_forced_check_once_products_are_stored_or_before_any_check(wired):
    assert not wired.scheduler._products_never_read()  # fresh install: the first check is due anyway
    wired.product_source.result = [product()]
    wired.check.run()
    assert not wired.scheduler._products_never_read()


def test_products_check_reads_only_the_product_list_and_sends_its_alerts(wired, clock):
    seed(wired, regional())  # also the first, quiet product read (an empty list)
    wired.product_source.result = [product()]
    wired.products.update()
    clock.advance(minutes=5)
    reads, pages_before = wired.product_source.reads, len(wired.board.pages())
    wired.product_source.result = [
        product(),
        product(link="https://example.test/p/eb05.html", title="EB-05", release_date=None),
    ]
    seen = []
    wired.scheduler.subscribe(lambda: seen.append(wired.scheduler.checking_products))
    wired.scheduler.trigger_products_check()
    wired.scheduler.run_once()
    assert wired.product_source.reads == reads + 1
    assert seen == [True, False] and not wired.scheduler.checking
    assert wired.board.notifications()[0].kind == "new_product"
    assert len(wired.board.pages()) == pages_before


def test_a_due_full_check_also_covers_a_requested_products_check(wired):
    wired.scheduler.trigger_products_check()
    wired.scheduler.run_once()  # nothing checked yet: the full check is due and reads products too
    assert wired.product_source.reads == 1
    wired.scheduler.run_once()
    assert wired.product_source.reads == 1  # the request was served by the full check


def test_background_lookups_run_side_by_side(wired, monkeypatch):
    """A slow lookup (bot-walled ticket pages) holds back no other: here each waits for the other."""
    barrier = threading.Barrier(2)

    def waiting(stop):
        barrier.wait(timeout=5)
        return False

    monkeypatch.setattr(wired.geocoding, "fill_missing", waiting)
    monkeypatch.setattr(wired.prices, "refresh", waiting)
    wired.scheduler._start_lookups()
    assert wired.scheduler.wait_for_lookups(10)
    assert not barrier.broken


@pytest.mark.regression
def test_listeners_are_called_one_at_a_time_while_lookups_finish_together(wired):
    """Lookups now finish side by side, each refreshing the window: listeners were called from several threads
    at once, and a subscription could change the list while it was being walked."""
    lock, inside, most = threading.Lock(), [0], [0]

    def listener():
        with lock:
            inside[0] += 1
            most[0] = max(most[0], inside[0])
        time.sleep(0.02)
        with lock:
            inside[0] -= 1

    wired.scheduler.subscribe(listener)
    threads = [threading.Thread(target=wired.scheduler._notify) for _ in range(4)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join(5)
    assert most[0] == 1


def test_timed_alerts_due_between_checks_are_sent_without_a_check(wired, clock, settings):
    seed(wired, regional(date_text="November 28-29, 2026", note="Registration begins 5th October 9AM(CEST)"))
    clock.now = dt.datetime(2026, 10, 5, 6, 40, tzinfo=dt.UTC)  # the check ran at the seed's time: not due again
    seen = []
    wired.scheduler.subscribe(lambda: seen.append("changed"))
    assert not wired.scheduler.check_due()
    wired.scheduler.run_once()
    assert "registration_opening" in [n.kind for n in wired.board.notifications()] and seen == ["changed"]


def test_a_products_check_with_nothing_new_sends_nothing(wired, clock):
    seed(wired, regional())
    clock.advance(minutes=5)
    sent = len(wired.board.notifications())
    wired.scheduler.trigger_products_check()
    wired.scheduler.run_once()
    assert len(wired.board.notifications()) == sent and not wired.scheduler.checking_products


def test_a_thread_that_will_not_stop_is_logged(wired, caplog):
    release = threading.Event()
    hung = threading.Thread(target=release.wait, args=(5,), name="hung-worker", daemon=True)
    hung.start()
    wired.scheduler._thread = hung
    try:
        with caplog.at_level(logging.ERROR, "bounty_board.application.scheduler"):
            wired.scheduler.stop(timeout=0.05)
    finally:
        release.set()
        hung.join(5)
    assert "thread hung-worker did not stop" in caplog.text


def test_lookups_already_running_are_not_started_twice(wired, monkeypatch):
    release, entered, runs = threading.Event(), threading.Event(), []

    def hung(stop):
        runs.append(1)
        entered.set()
        release.wait(5)
        return False

    monkeypatch.setattr(wired.geocoding, "fill_missing", hung)
    wired.scheduler._start_lookups()
    try:
        assert entered.wait(5)
        running = wired.scheduler._lookup_thread
        wired.scheduler._start_lookups()
        assert wired.scheduler._lookup_thread is running and runs == [1]
    finally:
        release.set()
    assert wired.scheduler.wait_for_lookups(5)


def test_a_listener_that_fails_does_not_stop_the_others(wired, caplog):
    heard = []

    def broken():
        raise RuntimeError("window gone")

    wired.scheduler.subscribe(broken)
    wired.scheduler.subscribe(lambda: heard.append(1))
    with caplog.at_level(logging.ERROR, "bounty_board.application.scheduler"):
        wired.scheduler._notify()
    assert heard == [1] and "scheduler listener failed" in caplog.text


@pytest.mark.regression
def test_the_home_address_never_reaches_the_log(wired, caplog):
    """The typed address was logged, and the log goes into the diagnostics file as it is, while the same file
    masks the address in the settings."""
    wired.geocoder.places = {"Rúa do Príncipe 1, Vigo": (42.24, -8.72)}
    with caplog.at_level(logging.DEBUG):
        wired.geocoding.set_home("Rúa do Príncipe 1, Vigo")
    assert "home location set" in caplog.text
    assert "Príncipe" not in caplog.text and "42.24" not in caplog.text
