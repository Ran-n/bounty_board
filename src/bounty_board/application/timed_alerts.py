#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.659005
Revised: 2026/10/27 19:06:22.571148

Use case: alerts that depend on the clock rather than on site changes.

- Reminder N days before a followed Regional starts. Sent once per date: if
  the date changes afterwards, a new reminder is due for the new date. With
  "entered only" on, just for the tournaments a saved player is going to.
- Registration opening, a configurable lead time before the moment parsed
  from the page's note. Sent once per note; still sent up to ``GRACE`` late
  when the PC was off at the time.

Other clock-driven alerts (store events, product releases) plug in through ``also``.
"""

import datetime as dt
import logging
from collections.abc import Sequence
from typing import Protocol

from bounty_board.application.clock import Clock, local_date
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.store import UnitOfWork, UnitOfWorkFactory
from bounty_board.domain import alerts
from bounty_board.domain.alerts import Alert, AlertKind
from bounty_board.domain.dates import parse_date_range
from bounty_board.domain.events import tournament_type
from bounty_board.domain.preferences import Settings
from bounty_board.domain.registration import parse_registration_opening
from bounty_board.domain.tracking import TrackedRegional

logger = logging.getLogger("bounty_board.application.timed_alerts")

GRACE = dt.timedelta(hours=12)


class DueAlerts(Protocol):
    def due(self) -> list[Alert]: ...


class TimedAlerts:
    def __init__(
        self, uow: UnitOfWorkFactory, settings: SettingsRepository, clock: Clock, also: Sequence[DueAlerts] = ()
    ) -> None:
        self._uow = uow
        self._settings = settings
        self._clock = clock
        self._also = also

    def due(self) -> list[Alert]:
        now, settings = self._clock(), self._settings.current
        due: list[Alert] = []
        with self._uow() as uow:
            titles = {p.page.url: p.page.title for p in uow.events.pages()}
            going = uow.attendance.all()
            for tracked in uow.events.regionals():
                kind = tournament_type(titles.get(tracked.regional.page_url, ""))
                if tracked.removed_at is None and settings.alerts_for(tracked.regional.region, kind):
                    due += self._for(uow, tracked, kind, settings, now, going=tracked.id in going)
        for other in self._also:
            due += other.due()
        if due:
            logger.info("%d timed alert(s) due", len(due))
        return due

    def _for(
        self, uow: UnitOfWork, tracked: TrackedRegional, kind: str, settings: Settings, now: dt.datetime, going: bool
    ) -> list[Alert]:
        found: list[Alert] = []
        regional, today = tracked.regional, local_date(now)
        span = parse_date_range(regional.date_text)
        reminds = settings.alerts.reminders and (going or not settings.alerts.reminders_entered_only)
        if reminds and span is not None:
            days_left = (span.start - today).days
            if 0 <= days_left <= settings.remind_days_before and not self._sent(
                uow, AlertKind.REMINDER, tracked.id, "date_text"
            ):
                found.append(alerts.reminder(tracked.id, regional, days_left, kind))
        if settings.alerts.registration_opening and regional.registration_note:
            opens = parse_registration_opening(regional.registration_note, span.start if span else None, today)
            lead = dt.timedelta(minutes=settings.registration_lead_minutes)
            if (
                opens is not None
                and opens - lead <= now <= opens + GRACE
                and not self._sent(uow, AlertKind.REGISTRATION_OPENING, tracked.id, "registration_note")
            ):
                found.append(alerts.registration_opening(tracked.id, regional, opens, kind))
        return found

    @staticmethod
    def _sent(uow: UnitOfWork, kind: AlertKind, regional_id: int, field: str) -> bool:
        return uow.notifications.sent_since(kind.value, regional_id, uow.events.last_change(regional_id, field))
