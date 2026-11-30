#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.442000
Revised: 2026/11/15 00:17:46.115009

Background worker: checks the site every N hours (sooner after a failure, and
at start-up when an upgrade left something never read: prizes, products),
sends timed alerts every minute, and after each check looks things up in the
background, all lookups side by side so a slow one (ticket pages) holds back
no other: any passed as ``first`` (the user's TCG+ entries, one quick call per
player), new venues on the map, ticket prices, local copies of prize pictures,
and any passed as ``also`` (product pictures). Each refreshes the window as
soon as it is done. The product list can also be read on its own, when asked
(``trigger_products_check``), and so can the store events near home
(``trigger_stores_check``: the Stores tab's radius was widened). After the
first iteration, and every 24 hours from then, it asks whether a new version
of the app is out (``UpdateChecker``), so the event check is never delayed.

Runs on its own thread; ``stop()`` ends it (and the lookup thread) cleanly.
Listeners are called whenever data may have changed, from the worker thread or
a lookup's, one call at a time.
"""

import datetime as dt
import logging
import threading
from collections.abc import Callable, Sequence

from bounty_board.application.check_site import CheckSite
from bounty_board.application.clock import Clock
from bounty_board.application.dispatch import Dispatcher
from bounty_board.application.failures import Source, failure_text
from bounty_board.application.fan_out import fan_out
from bounty_board.application.geocode_venues import GeocodeVenues
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.application.prize_pictures import PrizePictures
from bounty_board.application.products import Products
from bounty_board.application.store_events import StoreEvents
from bounty_board.application.ticket_prices import TicketPrices
from bounty_board.application.timed_alerts import TimedAlerts
from bounty_board.application.updates import UpdateChecker

logger = logging.getLogger("bounty_board.application.scheduler")

RETRY_AFTER_FAILURE = dt.timedelta(minutes=15)
TICK_SECONDS = 60.0

ITERATION, CHECK, STORES, PRODUCTS = "iteration", "check", "stores", "products"
"""The things whose failure the header shows (``Scheduler.last_error``), each until it works again."""

type Lookup = tuple[str, Callable[[threading.Event], int]]
"""A named background lookup: called with the stop flag, returns how many things changed (zero: nothing to
refresh). A ``bool`` answer is an ``int`` too."""


class Scheduler:
    def __init__(
        self,
        uow: UnitOfWorkFactory,
        check: CheckSite,
        timed: TimedAlerts,
        dispatcher: Dispatcher,
        geocode: GeocodeVenues,
        prices: TicketPrices,
        pictures: PrizePictures,
        products: Products,
        stores: StoreEvents,
        settings: SettingsRepository,
        clock: Clock,
        tick_seconds: float = TICK_SECONDS,
        first: Sequence[Lookup] = (),
        also: Sequence[Lookup] = (),
        allowed: Callable[[], bool] = lambda: True,
        updates: UpdateChecker | None = None,
    ) -> None:
        """``allowed`` says whether the app may work now (it is licensed): while it says no, the worker checks
        nothing, sends nothing and starts no lookups; ``resume`` starts them once it says yes again. ``updates``
        looks for a new version of the app after each iteration that finds it due, licensed or not."""
        self._uow = uow
        self._check = check
        self._timed = timed
        self._dispatcher = dispatcher
        self._geocode = geocode
        self._prices = prices
        self._pictures = pictures
        self._products = products
        self._stores = stores
        self._settings = settings
        self._clock = clock
        self._tick = tick_seconds
        self._first = tuple(first)
        self._also = tuple(also)
        self._allowed = allowed
        self._updates = updates
        self._stop = threading.Event()
        self._wake = threading.Event()
        self._force_check = False
        self._force_products = False
        self._force_stores = False
        self._thread: threading.Thread | None = None
        self._lookup_thread: threading.Thread | None = None
        self._listeners: list[Callable[[], None]] = []
        self._listeners_lock = threading.Lock()
        """Lookups finish side by side: listeners are called one at a time, and never while one is added."""
        self.checking = False
        self.checking_products = False
        """Reading the product list on its own (a full check reads it too, under ``checking``)."""
        self.checking_stores = False
        """Searching the store events on their own (a full check searches them too, under ``checking``)."""
        self.last_error = ""
        """What is wrong now, for the header: each problem stays until the thing that failed works again."""
        self._errors: dict[str, str] = {}
        self._failed_check_at: dt.datetime | None = None
        """When a check last crashed outright: the retry back-off counts from it. The crashed check closes its own
        run as failed (``CheckSite._abort``), which backs off too; this only matters when closing it failed."""
        self._lookups_lock = threading.Lock()
        """Lookups are started from the main thread and the worker's: one at most (Nominatim allows 1 request/s)."""
        self._lookups_running = False
        self._lookups_again = False
        """Asked for while a round was running: one more round follows it (a check stores new tournaments after
        the running round listed its work)."""

    def subscribe(self, listener: Callable[[], None]) -> None:
        with self._listeners_lock:
            self._listeners.append(listener)

    def start(self) -> None:
        if self._missing_prizes():
            logger.info("Regionals stored without prizes (upgraded database); checking now")
            self._force_check = True
        elif self._products_never_read():
            logger.info("checked before but the product list was never read (upgraded database); checking now")
            self._force_check = True
        self._thread = threading.Thread(target=self._loop, name="bounty-board-scheduler", daemon=True)
        self._thread.start()
        self._start_lookups()  # catch up on venues, prices and pictures left over from a previous session
        logger.info("scheduler started")

    def resume(self) -> None:
        """The app may work again (just licensed): run what is due now, and the lookups left over."""
        self._wake.set()
        self._start_lookups()

    def trigger_check(self) -> None:
        self._force_check = True
        self._wake.set()

    def trigger_products_check(self) -> None:
        """Read the product list now, without the rest of a check."""
        self._force_products = True
        self._wake.set()

    def trigger_stores_check(self) -> None:
        """Search the store events near home now, without the rest of a check."""
        self._force_stores = True
        self.checking_stores = True  # shown at once, not when the worker wakes
        self._wake.set()

    def stop(self, timeout: float = 10.0) -> None:
        self._stop.set()
        self._wake.set()
        for thread in (self._thread, self._lookup_thread):
            if thread is not None and not self._join(thread, timeout):
                logger.error("thread %s did not stop within %.0fs", thread.name, timeout)
        logger.info("scheduler stopped")

    def wait_for_lookups(self, timeout: float) -> bool:
        """Wait for the background lookups (venues, prices, pictures) to finish; ``True`` once none are running."""
        return self._join(self._lookup_thread, timeout)

    @staticmethod
    def _join(thread: threading.Thread | None, timeout: float) -> bool:
        """Join ``thread`` for up to ``timeout`` seconds; ``True`` when it is (now) not running."""
        if thread is not None and thread.is_alive():
            thread.join(timeout)
        return thread is None or not thread.is_alive()

    def check_due(self) -> bool:
        if self._failed_check_at is not None and self._clock() - self._failed_check_at < RETRY_AFTER_FAILURE:
            return False  # only when the crashed check could not even close its run as failed
        with self._uow() as uow:
            last = uow.runs.last()
        if last is None or last.outcome is None:
            return True
        interval = dt.timedelta(hours=max(1, self._settings.current.check_interval_hours))
        wait = interval if last.outcome.ok else RETRY_AFTER_FAILURE
        return self._clock() - last.started_at >= wait

    def _missing_prizes(self) -> bool:
        """Tournaments are listed but no prizes are stored at all: data from before prizes were read (migration 0003
        cleared them all). One page without a prize table (a festival page) is normal and doesn't count."""
        with self._uow() as uow:
            tracked, prizes = uow.events.regionals(), uow.prizes.all()
        return not prizes and any(t.removed_at is None for t in tracked)

    def _products_never_read(self) -> bool:
        """A check has run but no product list is stored: a database from before products were read (migration
        0009), which would otherwise show an empty Products tab until the next check is due."""
        with self._uow() as uow:
            return uow.runs.last_successful() is not None and uow.products.last_read() is None

    def run_once(self) -> None:
        """One scheduler iteration: a check if due (or requested), otherwise timed alerts; nothing while the app
        may not work (a requested check waits for it). Then the new-version check, when it is due."""
        self._run_work()
        self._check_updates()

    def _check_updates(self) -> None:
        """Ask for a new version when due; its failure is kept in the checker's status, never the header's."""
        if self._updates is not None and self._updates.due(self._clock()):
            self._updates.check()
            self._notify()

    def _run_work(self) -> None:
        if not self._allowed():
            return
        if self._force_check or self.check_due():
            self._force_check = self._force_products = self._force_stores = False  # a full check does them all
            self._run_check()
        elif self._force_products or self._force_stores:
            if self._force_products:
                self._force_products = False
                self._run_products_check()
            if self._force_stores:
                self._force_stores = False
                self._run_stores_check()
        else:
            due = self._timed.due()
            if due:
                self._dispatcher.dispatch(due)
                self._notify()

    def _loop(self) -> None:
        while not self._stop.is_set():
            try:
                self.run_once()
                changed = self._set_error(ITERATION, "")
            except Exception as ex:  # keep the worker alive; the error is logged and shown in the UI
                logger.exception("scheduler iteration failed")
                changed = self._set_error(ITERATION, failure_text(ex, Source.OFFICIAL_SITE))
            if changed:
                self._notify()
            self._wake.wait(self._tick)
            self._wake.clear()

    def _run_check(self) -> None:
        self.checking = True
        self._notify()
        try:
            try:
                report = self._check.run()
            except Exception as ex:  # its run is closed as failed unless that failed too: the back-off is kept here
                logger.exception("scheduled check crashed")
                self._failed_check_at = self._clock()
                self._set_error(CHECK, failure_text(ex, Source.OFFICIAL_SITE))
                return
            self._failed_check_at = None
            # A full check reads every source: each one's header error is set from this check, or cleared by it.
            self._set_error(CHECK, "" if report.outcome.ok else report.outcome.error)
            self._set_error(STORES, report.stores_problem)
            self._set_error(PRODUCTS, report.products_problem)
        finally:
            self.checking = self.checking_products = self.checking_stores = False  # requested ones served too
            self._notify()
        self._start_lookups()

    def _run_products_check(self) -> None:
        self.checking_products = True
        self._notify()
        try:
            update = self._products.update()
            if update.alerts:
                self._dispatcher.dispatch(update.alerts)
            self._set_error(PRODUCTS, update.problem)
        finally:
            self.checking_products = False
            self._notify()

    def _run_stores_check(self) -> None:
        self.checking_stores = True
        self._notify()
        try:
            update = self._stores.update()
            if update.alerts:
                self._dispatcher.dispatch(update.alerts)
            self._set_error(STORES, update.problem)  # shown in the header, like a failed iteration
        finally:
            self.checking_stores = False
            self._notify()

    def _set_error(self, source: str, text: str) -> bool:
        """Set (or, with no text, clear) what ``source`` has wrong; ``True`` when the header's text changed."""
        if text:
            self._errors[source] = text
        else:
            self._errors.pop(source, None)
        shown = " ".join(self._errors.values())
        changed = shown != self.last_error
        self.last_error = shown
        return changed

    def _start_lookups(self) -> None:
        if not self._allowed():
            return
        with self._lookups_lock:  # check and start as one step: two lookup threads would break Nominatim's 1 req/s
            if self._lookups_running:
                self._lookups_again = True
                return
            self._lookups_running = True
            self._lookup_thread = self._new_lookup_thread()
            self._lookup_thread.start()

    def _new_lookup_thread(self) -> threading.Thread:
        lookups = (
            *self._first,
            ("venue geocoding", self._geocode.fill_missing),
            ("ticket prices", self._prices.refresh),
            ("prize pictures", self._pictures.fill_missing),
            *self._also,
        )

        def one(named: Lookup) -> None:
            """A lookup's failure is logged and leaves the others running; each refreshes the window when done."""
            name, lookup = named
            try:
                if lookup(self._stop):
                    self._notify()
            except Exception:
                logger.exception("%s failed", name)

        def work() -> None:
            try:
                while True:
                    for _ in fan_out(lookups, one, len(lookups), "bounty-board-lookup", self._stop):
                        pass
                    with self._lookups_lock:  # asked again and ending are one step: no request falls between
                        if not self._lookups_again or self._stop.is_set():
                            self._lookups_running = False
                            return
                        self._lookups_again = False
            except BaseException:
                with self._lookups_lock:
                    self._lookups_running = False
                raise

        return threading.Thread(target=work, name="bounty-board-lookups", daemon=True)

    def _notify(self) -> None:
        with self._listeners_lock:
            for listener in self._listeners:
                try:
                    listener()
                except Exception:
                    logger.exception("scheduler listener failed")
