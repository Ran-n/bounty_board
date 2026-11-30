#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:20.467780
Revised: 2026/11/15 00:17:35.383659

A second and third try for reads that failed for a moment, in one place for every adapter that fetches pages.

Only idempotent reads (GET, HEAD) are tried again: a write that failed after reaching the server may have
happened, and sending it twice could enter or withdraw a player twice. A try is repeated after a connection
error or timeout, or an answer of 429 (waiting as long as the server's ``Retry-After`` asks, up to
``MAX_WAIT_S``), 502, 503 or 504. Every other answer, including 403 and 404, is final at once.

The waits end when the app shuts down (``stop_retries``): a thread waiting to try again wakes at once and gives
up with the last answer or error, and no read is tried again afterwards.
"""

import logging
import threading
from typing import Any

import httpx

from bounty_board.adapters.http_errors import one_line, safe_url

logger = logging.getLogger("bounty_board.adapters.http_retry")

ATTEMPTS = 3
BACKOFF_S = 1.0
"""Wait before the second try; doubled before each later one."""
MAX_WAIT_S = 10.0
"""The longest the app waits between tries, whatever ``Retry-After`` asks."""
READS = frozenset({"GET", "HEAD"})
TRANSIENT_STATUSES = frozenset({429, 502, 503, 504})
stopping = threading.Event()
"""Set when the app shuts down: waits between tries end and no read is tried again."""


def stop_retries() -> None:
    """Called on shutdown: threads waiting to try a read again wake up and give up with the last answer or error."""
    stopping.set()


def resume_retries() -> None:
    """Allow retries again (a new container, and tests, after ``stop_retries``)."""
    stopping.clear()


def send(client: httpx.Client, method: str, url: str, *, stream: bool = False, **kwargs: Any) -> httpx.Response:
    """``client.request`` that tries a read again when it failed for a moment; other methods are sent once.

    The last try's response is returned, or its error raised, as if there had been no retries. The caller
    still decides what a response means (``raise_for_status``). With ``stream`` the body is left unread (a
    download): the caller reads it and must close the response; a try that is repeated is closed here.
    """
    attempts = ATTEMPTS if method.upper() in READS else 1
    for attempt in range(1, attempts + 1):
        last = attempt == attempts
        try:
            response = _request(client, method, url, stream, kwargs)
        except (httpx.ConnectError, httpx.TimeoutException) as ex:
            if last or not _wait(attempt, None, f"{safe_url(url)}: {one_line(ex)}"):
                raise
            continue
        if response.status_code not in TRANSIENT_STATUSES or last:
            return response
        if not _wait(attempt, response, f"{safe_url(url)}: HTTP {response.status_code}"):
            return response
        response.close()
    raise AssertionError("unreachable: the last attempt returns or raises")  # pragma: no cover


def _request(client: httpx.Client, method: str, url: str, stream: bool, kwargs: dict[str, Any]) -> httpx.Response:
    if not stream:
        return client.request(method, url, **kwargs)
    options = dict(kwargs)
    follow = options.pop("follow_redirects", httpx.USE_CLIENT_DEFAULT)
    return client.send(client.build_request(method, url, **options), stream=True, follow_redirects=follow)


def _wait(attempt: int, response: httpx.Response | None, what: str) -> bool:
    """Wait before the next try; ``False`` when the app is shutting down (before or during the wait): no more tries."""
    if stopping.is_set():
        logger.info("%s; not trying again, the app is shutting down", what)
        return False
    pause = min(BACKOFF_S * 2 ** (attempt - 1), MAX_WAIT_S)
    asked = _retry_after(response) if response is not None and response.status_code == 429 else None
    if asked is not None:
        pause = min(asked, MAX_WAIT_S)
    logger.info("%s; trying again in %.1f s (attempt %d of %d)", what, pause, attempt + 1, ATTEMPTS)
    _pause(pause)
    return not stopping.is_set()


def _pause(seconds: float) -> None:
    stopping.wait(seconds)


def _retry_after(response: httpx.Response) -> float | None:
    """Seconds a ``Retry-After`` header asks to wait; ``None`` when absent or not a number of seconds (a date)."""
    try:
        seconds = float(response.headers["Retry-After"])
    except (KeyError, ValueError):
        return None
    return seconds if seconds >= 0 else None  # also false for "nan"
