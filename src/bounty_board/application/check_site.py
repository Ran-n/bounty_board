#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.074870
Revised: 2026/11/01 17:05:14.620491

Use case: check the site, record what changed, and alert about it.

The very first check sends one summary instead of one alert per event (and
quietly logs the reminders that summary already covers).

Store events (Bandai TCG+) are searched in the same run, alongside the
official site, so a site outage doesn't hold their alerts back. The product
list is read in the same run too, and its alerts go out even when the event
list can't be read. Those three sources are read at once, and the tournament
pages side by side (``PAGES_AT_ONCE``), each then recorded in the site's order.
"""

import datetime as dt
import logging
from dataclasses import dataclass

from bounty_board.application.alert_policy import page_alerts, regional_alerts
from bounty_board.application.clock import Clock, local_date
from bounty_board.application.dispatch import Dispatcher
from bounty_board.application.failures import Source, failure_text
from bounty_board.application.fan_out import Outcome, call, fan_out
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.site import EventSource, SiteLayoutError, SourceError
from bounty_board.application.ports.store import RunOutcome, UnitOfWorkFactory
from bounty_board.application.products import Products, ProductUpdate
from bounty_board.application.store_events import StoreEvents, StoreUpdate
from bounty_board.application.timed_alerts import TimedAlerts
from bounty_board.domain import alerts
from bounty_board.domain.alerts import Alert, AlertKind
from bounty_board.domain.dates import parse_date_range
from bounty_board.domain.diff import diff_pages, diff_regionals
from bounty_board.domain.events import EventPage, tournament_type
from bounty_board.domain.preferences import Settings
from bounty_board.domain.prizes import prize_change
from bounty_board.i18n import t, tn

logger = logging.getLogger("bounty_board.application.check_site")

PAGES_AT_ONCE = 6
"""Official-site pages read at once: the site's CDN serves this many side by side without refusing any."""


@dataclass(frozen=True, slots=True)
class CheckReport:
    outcome: RunOutcome
    first_run: bool = False


class CheckSite:
    def __init__(
        self,
        uow: UnitOfWorkFactory,
        source: EventSource,
        stores: StoreEvents,
        products: Products,
        dispatcher: Dispatcher,
        timed: TimedAlerts,
        settings: SettingsRepository,
        clock: Clock,
    ) -> None:
        self._uow = uow
        self._source = source
        self._stores = stores
        self._products = products
        self._dispatcher = dispatcher
        self._timed = timed
        self._settings = settings
        self._clock = clock

    def run(self) -> CheckReport:
        logger.info("site check started")
        with self._uow() as uow:
            run_id = uow.runs.start(self._clock())
            first_run = uow.events.is_empty()
        stores_job, products_job, pages_job = fan_out(
            (self._stores.update, self._products.update, self._source.fetch_event_pages),
            call,
            3,
            "site-check",
        )
        # Each source has already stored what it read: one source's bug must not drop the others' alerts.
        stores = _or_failed(stores_job, StoreUpdate, "failure.store_events", Source.TCG_PLUS)
        products = _or_failed(products_job, ProductUpdate, "failure.products", Source.OFFICIAL_SITE)
        early = stores.alerts + products.alerts
        try:
            pages = pages_job.result()
        except SiteLayoutError as ex:
            logger.error("site check failed: %s", ex)
            problem = failure_text(ex, Source.OFFICIAL_SITE)
            self._dispatcher.dispatch([alerts.site_warning(problem), *early])
            return self._finish(run_id, _failed(problem, stores.found), first_run)
        except SourceError as ex:
            logger.warning("site check failed: %s", ex)
            self._dispatcher.dispatch(early)
            return self._finish(run_id, _failed(failure_text(ex, Source.OFFICIAL_SITE), stores.found), first_run)
        except Exception as ex:  # a bug: still send what the other sources found and close the run
            logger.exception("site check failed")
            self._dispatcher.dispatch(early)
            return self._finish(run_id, _failed(failure_text(ex, Source.OFFICIAL_SITE), stores.found), first_run)

        found, warnings, regional_count, problems = self._update(
            pages, self._clock(), self._settings.current, first_run
        )
        problems += [p for p in (stores.problem, products.problem) if p]
        if first_run:
            # Store events and products found before the event list was ever read can't wait for the summary.
            self._dispatcher.dispatch(early + warnings)
            self._first_run_summary(pages)
            sent = 1 + len(early) + len(warnings)
        else:
            found += warnings + early + self._timed.due()
            self._dispatcher.dispatch(found)
            sent = len(found)
        outcome = RunOutcome(True, len(pages), regional_count, sent, "\n".join(problems), stores.found)
        return self._finish(run_id, outcome, first_run)

    def _update(
        self, pages: list[EventPage], now: dt.datetime, settings: Settings, first_run: bool
    ) -> tuple[list[Alert], list[Alert], int, list[str]]:
        """Record what changed; returns its alerts, warnings about pages the parser couldn't fully read,
        the number of tournaments found and the problems met."""
        with self._uow() as uow:
            stored = uow.events.stored_pages()
            page_diff = diff_pages(stored, {p.url: p for p in pages})
            uow.events.apply_page_diff(page_diff, now)
        # The first run sends a summary instead of per-page alerts, so it needs no locations.
        locations = {} if first_run or not settings.alerts.new_events else self._locations(page_diff.added)
        today = local_date(now)
        found = page_alerts(page_diff, {url: s.page for url, s in stored.items()}, settings, today, locations)
        regional_count, problems, warnings = 0, [], []
        titles = {p.url: p.title for p in pages}
        listings = fan_out(
            self._source.tournament_pages(pages), self._source.fetch_regionals, PAGES_AT_ONCE, "tournament-page"
        )
        for outcome in listings:
            url = outcome.item
            if isinstance(outcome.error, SourceError):
                logger.warning("tournament page %s unreadable: %s", url, outcome.error)
                problems.append(
                    t("failure.on_page", page=titles[url], error=failure_text(outcome.error, Source.OFFICIAL_SITE))
                )
                continue
            listing = outcome.result()
            if listing.missed:
                warning = self._missed_venues(titles[url], url, listing.missed, problems)
                if warning is not None:
                    warnings.append(warning)
            with self._uow() as uow:
                stored_regionals = uow.events.stored_regionals(url)
            scraped = listing.regionals
            if not scraped:
                # Diffing an empty list would mark every stored event removed. A page that never
                # listed any (side-event pages) is fine; one that used to is a parsing problem.
                if any(not s.removed for s in stored_regionals):
                    logger.warning("no regionals parsed on %s, which listed some before; skipped", url)
                    problems.append(t("failure.no_regionals", page=titles[url]))
                else:
                    logger.debug("no regionals listed on %s", url)
                continue
            with self._uow() as uow:
                regional_diff = diff_regionals(stored_regionals, scraped)
                new_ids = uow.events.apply_regional_diff(regional_diff, now)
                if listing.prizes:
                    stored_prizes = uow.prizes.all().get(url)
                    change = prize_change(stored_prizes, listing.prizes) if stored_prizes else None
                    if change is not None:
                        uow.events.add_page_changes(url, (change,), now)
                        logger.info("prizes changed on %s", url)
                    uow.prizes.replace(url, listing.prizes)
                    uow.prizes.replace_pictures(url, listing.pictures)
                else:
                    logger.warning("no prize table parsed on %s; keeping the stored one", url)
            previous = {s.id: s.regional for s in stored_regionals}
            found += regional_alerts(regional_diff, new_ids, previous, settings, today, tournament_type(titles[url]))
            regional_count += len(scraped)
        return found, warnings, regional_count, problems

    def _missed_venues(self, title: str, url: str, missed: int, problems: list[str]) -> Alert | None:
        """Report venues a page names but the parser couldn't read: every run in the log and the run's
        problems, and once per page as an alert (``None`` once that was sent)."""
        logger.warning("%d venue(s) on %s could not be parsed; the page layout is new", missed, url)
        problems.append(tn("failure.missed_venues", missed, page=title))
        with self._uow() as uow:
            if uow.notifications.sent_for_page(AlertKind.SITE_WARNING.value, url, None):
                return None
        return alerts.missed_venues(title, url, missed)

    def _locations(self, pages: list[EventPage]) -> dict[str, list[str]]:
        """The venues of each new page; a page that can't be read is left out, and its alert says so."""
        found = {}
        for outcome in fan_out([p.url for p in pages], self._source.fetch_locations, PAGES_AT_ONCE, "page-location"):
            if isinstance(outcome.error, SourceError):
                logger.warning("could not read the location of %s: %s", outcome.item, outcome.error)
                continue
            found[outcome.item] = outcome.result()
        return found

    def _first_run_summary(self, pages: list[EventPage]) -> None:
        settings, today = self._settings.current, local_date(self._clock())
        with self._uow() as uow:
            tracked = uow.events.regionals()
        titles = {p.url: p.title for p in pages}
        upcoming = []
        for one in tracked:
            span, kind = (
                parse_date_range(one.regional.date_text),
                tournament_type(titles.get(one.regional.page_url, "")),
            )
            if settings.alerts_for(one.regional.region, kind) and span is not None and span.end >= today:
                upcoming.append((span.start, one.regional, kind))
        upcoming.sort(key=lambda entry: entry[0])
        self._dispatcher.record(self._timed.due())
        self._dispatcher.dispatch([alerts.summary(pages, [(r, kind) for _, r, kind in upcoming])])

    def _finish(self, run_id: int, outcome: RunOutcome, first_run: bool) -> CheckReport:
        with self._uow() as uow:
            uow.runs.finish(run_id, outcome, self._clock())
        logger.info(
            "site check finished ok=%s pages=%d regionals=%d store_events=%d alerts=%d",
            outcome.ok,
            outcome.pages_found,
            outcome.regionals_found,
            outcome.store_events_found,
            outcome.alerts,
        )
        return CheckReport(outcome, first_run)


def _or_failed[U: (StoreUpdate, ProductUpdate)](outcome: Outcome, empty: type[U], key: str, source: Source) -> U:
    """The source's update; when reading it broke on a bug, an empty one that says so (the error logged)."""
    try:
        return outcome.result()
    except Exception as ex:  # SourceError is handled inside the source; anything reaching here is a bug
        logger.exception("%s failed", key)
        return empty(problem=t(key, error=failure_text(ex, source)))


def _failed(error: str, store_events: int) -> RunOutcome:
    return RunOutcome(ok=False, error=error, store_events_found=store_events)
