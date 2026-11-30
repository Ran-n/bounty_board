#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.221335
Revised: 2026/11/15 00:17:43.637859

Use case: record alerts in the notification log and deliver them on every
enabled channel, batched into one message per channel so a busy check doesn't
fire a dozen toasts; a ``per_alert`` channel (Telegram) gets one message per
alert instead, alerts about a tournament page carrying its prize picture
(``AlertPictures``). Players with their own contacts also get the alerts about
their events (``PlayerAlerts``). The channels and the players' contacts are
sent to side by side, each channel's own messages still in order, so a slow
mail server holds back no Telegram message.
"""

import logging
from dataclasses import dataclass
from functools import partial

from bounty_board.application.alert_pictures import AlertPictures
from bounty_board.application.batches import BatchDelivery, deliver
from bounty_board.application.clock import Clock
from bounty_board.application.fan_out import call, fan_out
from bounty_board.application.player_alerts import PlayerAlerts
from bounty_board.application.ports.notify import Message, Notifier
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.store import Delivery, NewNotification, UnitOfWorkFactory
from bounty_board.domain import alerts as alerts_domain
from bounty_board.domain.alerts import Alert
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
        players: PlayerAlerts | None = None,
        pictures: AlertPictures | None = None,
    ) -> None:
        self._uow = uow
        self._notifiers = notifiers
        self._settings = settings
        self._clock = clock
        self._fallback_link = fallback_link
        self._players = players
        self._pictures = pictures

    def dispatch(self, alerts: list[Alert]) -> DispatchResult:
        if not alerts:
            return DispatchResult((), ())
        ids = self.record(alerts)
        if self._pictures is not None:
            alerts = self._pictures.add(alerts)
        settings = self._settings.current
        channels = [n for n in self._notifiers if n.is_enabled(settings)]
        if not channels:
            logger.warning("%d alert(s) logged but no notification channel is enabled", len(alerts))

        def to_channel(n: Notifier) -> list[BatchDelivery]:
            return deliver(
                partial(n.send, settings=settings), n.per_alert, alerts, range(len(alerts)), self._compose, n.channel
            )

        jobs = [partial(to_channel, n) for n in channels]
        if self._players is not None:
            jobs.append(partial(self._players.send, alerts, self._compose, settings))
        sent: list[BatchDelivery] = []
        for outcome in fan_out(jobs, call, len(jobs), "alert-channel"):
            if outcome.error is not None:  # the others' messages are out already: they still get their delivery rows
                logger.error("sending alerts on one channel failed", exc_info=outcome.error)
                continue
            sent += outcome.result()
        return self._keep(ids, sent)

    def test_player(self, player_id: int) -> DispatchResult:
        """Log a test alert and send it to one player's own contacts only."""
        test = [alerts_domain.test()]
        # sent before it is logged: an unknown player raises before a test with no delivery is left in the log
        sent = (
            []
            if self._players is None
            else self._players.send_test(player_id, test, self._compose, self._settings.current)
        )
        return self._keep(self.record(test), sent)

    def _keep(self, ids: tuple[int, ...], sent: list[BatchDelivery]) -> DispatchResult:
        """Record each delivery on the alerts it carried."""
        now = self._clock()
        with self._uow() as uow:
            for d in sent:
                for i in d.indexes:
                    uow.notifications.add_delivery(ids[i], d.delivery, now)
        return DispatchResult(ids, tuple(d.delivery for d in sent))

    def record(self, alerts: list[Alert]) -> tuple[int, ...]:
        """Log alerts without delivering them (used for what the first-run summary already covers)."""
        if not alerts:
            return ()
        now = self._clock()
        with self._uow() as uow:
            ids = tuple(uow.notifications.add(_to_notification(a), now) for a in alerts)
        logger.info("logged %d alert(s): %s", len(alerts), " | ".join(a.headline for a in alerts))
        return ids

    def _compose(self, alerts: list[Alert]) -> Message:
        return compose(alerts, self._fallback_link)


def compose(alerts: list[Alert], fallback_link: str) -> Message:
    if len(alerts) == 1:
        alert = alerts[0]
        title, link = f"{APP_TITLE}: {alert.headline}", alert.link or fallback_link
        return Message(title, (alert.headline,), alert.detail, link, alert.image)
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
