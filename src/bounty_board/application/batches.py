#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 22:36:17.984182
Revised: 2026/11/01 17:05:14.503473

Splitting a batch of alerts into the messages a channel gets: one for the
whole batch, or one per alert when the channel is ``per_alert`` (Telegram).
Shared by the main channels (``Dispatcher``) and the players' own addresses
(``PlayerAlerts``).
"""

import logging
from collections.abc import Callable, Sequence
from dataclasses import dataclass

from bounty_board.application.ports.notify import Message, NotifyError
from bounty_board.application.ports.store import Delivery
from bounty_board.domain.alerts import Alert
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.application.batches")

Compose = Callable[[list[Alert]], Message]


@dataclass(frozen=True, slots=True)
class BatchDelivery:
    """One message's delivery on one channel, covering the alerts at ``indexes`` of the batch."""

    indexes: tuple[int, ...]
    delivery: Delivery


def deliver(
    send: Callable[[Message], None],
    per_alert: bool,
    alerts: Sequence[Alert],
    indexes: Sequence[int],
    compose: Compose,
    label: str,
) -> list[BatchDelivery]:
    """Send the alerts at ``indexes`` through ``send``, as one message or one each; ``label`` names the
    deliveries. A failed message (a bug included) is logged and recorded; the others are still sent."""
    groups = [(i,) for i in indexes] if per_alert else [tuple(indexes)]
    done = []
    for group in groups:
        try:
            send(compose([alerts[i] for i in group]))
        except NotifyError as ex:
            logger.error("%s delivery failed: %s", label, ex)
            done.append(BatchDelivery(group, Delivery(label, False, str(ex))))
            continue
        except Exception:  # a bug in a notifier: record it like a failure, the other messages still go out
            logger.exception("%s delivery failed", label)
            done.append(BatchDelivery(group, Delivery(label, False, t("failure.bug"))))
            continue
        logger.info("%s delivery sent", label)
        done.append(BatchDelivery(group, Delivery(label, True, "")))
    return done
