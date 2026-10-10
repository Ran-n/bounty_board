#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.221335
Revised: 2026/10/10 00:12:52.069499

Use case: record alerts in the notification log and deliver them on every
enabled channel, batched into one message per channel so a busy check doesn't
fire a dozen toasts.
"""

import logging
from dataclasses import dataclass

from bounty_board.application.clock import Clock
from bounty_board.application.ports.notify import Message, Notifier, NotifyError
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.store import Delivery, NewNotification, UnitOfWorkFactory
from bounty_board.domain.alerts import Alert
from bounty_board.domain.preferences import Settings
from bounty_board.i18n import t, tn

logger = logging.getLogger("bounty_board.application.dispatch")

APP_TITLE = "Bounty Board"


@dataclass(frozen=True, slots=True)
class DispatchResult:
    notification_ids: tuple[int, ...]
    deliveries: tuple[Delivery, ...]

    @property
    def failures(self) -> tuple[Delivery, ...]:
        return tuple(d for d in self.deliveries if not d.ok)


class Dispatcher:
    def __init__(
        self,
        uow: UnitOfWorkFactory,
        notifiers: list[Notifier],
        settings: SettingsRepository,
        clock: Clock,
        fallback_link: str,
    ) -> None:
        self._uow = uow
        self._notifiers = notifiers
        self._settings = settings
        self._clock = clock
        self._fallback_link = fallback_link

    def dispatch(self, alerts: list[Alert]) -> DispatchResult:
        if not alerts:
            return DispatchResult((), ())
        ids = self.record(alerts)
        settings = self._settings.current
        message = compose(alerts, self._fallback_link)
        deliveries = tuple(self._deliver(n, message, settings) for n in self._notifiers if n.is_enabled(settings))
        if not deliveries:
            logger.warning("%d alert(s) logged but no notification channel is enabled", len(alerts))
        now = self._clock()
        with self._uow() as uow:
            for notification_id in ids:
                for delivery in deliveries:
                    uow.notifications.add_delivery(notification_id, delivery, now)
        return DispatchResult(ids, deliveries)

    def record(self, alerts: list[Alert]) -> tuple[int, ...]:
        """Log alerts without delivering them (used for what the first-run summary already covers)."""
        if not alerts:
            return ()
        now = self._clock()
        with self._uow() as uow:
            ids = tuple(uow.notifications.add(_to_notification(a), now) for a in alerts)
        logger.info("logged %d alert(s): %s", len(alerts), " | ".join(a.headline for a in alerts))
        return ids

    def _deliver(self, notifier: Notifier, message: Message, settings: Settings) -> Delivery:
        try:
            notifier.send(message, settings)
        except NotifyError as ex:
            logger.error("%s delivery failed: %s", notifier.channel, ex)
            return Delivery(notifier.channel, False, str(ex))
        return Delivery(notifier.channel, True, "")


def compose(alerts: list[Alert], fallback_link: str) -> Message:
    if len(alerts) == 1:
        alert = alerts[0]
        return Message(f"{APP_TITLE}: {alert.headline}", (alert.headline,), alert.detail, alert.link or fallback_link)
    title = f"{APP_TITLE}: {tn('dispatch.updates', len(alerts))}"
    body = "\n\n".join(a.detail for a in alerts) + "\n\n" + t("dispatch.all_events", link=fallback_link)
    return Message(title, tuple(a.headline for a in alerts), body, fallback_link)


def _to_notification(alert: Alert) -> NewNotification:
    return NewNotification(
        kind=alert.kind.value,
        title=alert.headline,
        body=alert.detail,
        link=alert.link,
        regional_id=alert.regional_id,
        page_url=alert.page_url,
        store_event_id=alert.store_event_id,
        product_id=alert.product_id,
    )
