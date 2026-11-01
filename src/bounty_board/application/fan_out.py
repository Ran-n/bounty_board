#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 15:48:11.663463
Revised: 2026/11/01 17:05:26.364261

Independent pieces of work (pages, pictures, ticket pages, background
lookups) run side by side on a bounded pool instead of one after another.

``fan_out`` yields each item's ``Outcome`` in the items' own order, as soon as
it and the ones before it are done, so callers keep their order (alerts,
problems) and still store results as they come. A failure stays with its item:
the others still run, and the caller decides which errors are expected (log
and go on) and which aren't (``Outcome.result`` raises them again). Once
``stop`` is set, items not yet started are skipped and the iteration ends
after the ones already running. A caller that leaves the iteration early (an
unexpected error raised again) still waits for the queued items, so one
failure never cancels the others.
"""

import logging
import threading
from collections.abc import Callable, Iterable, Iterator
from concurrent.futures import Future, ThreadPoolExecutor
from dataclasses import dataclass

logger = logging.getLogger("bounty_board.application.fan_out")


@dataclass(frozen=True, slots=True)
class Outcome[T, R]:
    item: T
    value: R | None = None
    error: Exception | None = None

    def result(self) -> R:
        """The value, or the item's failure raised again."""
        if self.error is not None:
            raise self.error
        return self.value  # type: ignore[return-value]


def call[R](job: Callable[[], R]) -> R:
    """``work`` for a fan-out over jobs that take no argument (several sources read at once)."""
    return job()


class _Skipped(Exception):
    """An item not started because ``stop`` was set first."""


def fan_out[T, R](
    items: Iterable[T],
    work: Callable[[T], R],
    workers: int,
    name: str,
    stop: threading.Event | None = None,
) -> Iterator[Outcome[T, R]]:
    """Run ``work`` on every item with at most ``workers`` at once; ``name`` prefixes the worker threads."""
    items = list(items)
    if not items:
        return

    def guarded(item: T) -> R:
        if stop is not None and stop.is_set():
            raise _Skipped
        return work(item)

    pool = ThreadPoolExecutor(max_workers=max(1, min(workers, len(items))), thread_name_prefix=name)
    try:
        futures: list[Future[R]] = [pool.submit(guarded, item) for item in items]
        for done, (item, future) in enumerate(zip(items, futures, strict=True)):
            try:
                yield Outcome(item, value=future.result())
            except _Skipped:
                logger.debug("%s: stopped with %d of %d item(s) done", name, done, len(items))
                return
            except Exception as ex:  # kept with its item; the caller sorts expected failures from the rest
                yield Outcome(item, error=ex)
    finally:
        pool.shutdown(wait=True)  # items already queued still run (or skip themselves once stop is set)
