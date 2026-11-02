#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 12:41:14.517620
Revised: 2026/11/02 08:40:59.346906

``StoreEventDetailSource`` for Bandai TCG+: the event page its own app and
site show, read without an account.

- ``GET /api/user/event/{id}`` answers ``{"success": {"event": {...},
  "count_applicants": N, "event_change_log": [...]}}``;
- the event names its formats by ``game_format_ids``, whose names come from
  ``GET /api/masterdata`` (``game_format``: ``{"226": {"id": 226,
  "format_name": "..."}}``), read once and kept.

A change log entry is ``{"updated_at": ..., "value": [{"item_name":
"startDatetime", "old_value": ..., "new_value": ...}]}``; known item names
become the app's own field names, the rest are put in words.
"""

import json
import logging
import re
import threading
import time
from collections.abc import Callable
from typing import Any

from bounty_board.adapters.official_site.client import SiteClient
from bounty_board.adapters.tcg_plus.account import API_BASE_URL
from bounty_board.adapters.tcg_plus.parser import clean_text, key_words, moment, whole_number
from bounty_board.application.ports.site import SiteLayoutError, SourceError
from bounty_board.domain.store_event_details import EventStatus, LoggedChange, StoreEventDetails

logger = logging.getLogger("bounty_board.adapters.tcg_plus.details")

EVENT_URL = API_BASE_URL + "/user/event/{}"
MASTER_URL = API_BASE_URL + "/masterdata"

STATUSES = {
    11: EventStatus.ACCEPTING,
    21: EventStatus.CLOSED,
    31: EventStatus.DRAWN,
    51: EventStatus.RUNNING,
    61: EventStatus.FINISHED,
}
"""TCG+ ``status_id`` → status (master data ``event_status``)."""
LOGGED_FIELDS = {
    "startDatetime": "starts_at",
    "endDate": "end_date",
    "maxJoinCount": "capacity",
    "entryFee": "entry_fee",
    "applyStartDatetime": "registration_opens_at",
    "applyEndDatetime": "registration_closes_at",
    "eventSeriesTitle": "series",
    "streetAddress": "address",
}
"""TCG+ change log item names the app has a name for."""
MASTER_RETRY_S = 300.0
"""After the master data could not be read, how long before the next detail page tries it again."""


class TcgPlusEventDetails:
    def __init__(self, client: SiteClient) -> None:
        self._client = client
        self._formats: dict[int, str] = {}
        self._unnamed: set[int] = set()
        """Format IDs the last master data read had no name for, so they don't read it again."""
        self._master_failed_at: float | None = None
        """When the last master data read failed (``time.monotonic``); no new read is tried for ``MASTER_RETRY_S``."""
        self._lock = threading.Lock()
        """Guards the state above only; never held across a network read."""
        self._reading: threading.Event | None = None
        """The master data read in flight, if any, as an event that is set when it ends: no two reads at once."""

    def details(self, event_id: int) -> StoreEventDetails:
        body = self._json(EVENT_URL.format(event_id), f"event {event_id}")
        return parse_event_details(body, self._format_names)

    def _format_names(self, ids: list[int]) -> tuple[str, ...]:
        """Names of the formats with these IDs, reading the master data the first time one is unknown (once per
        ID: one it had no name for stays left out until a new format turns up)."""
        self._ensure_formats(ids)
        with self._lock:
            missing = [i for i in ids if i not in self._formats]
            if missing:
                logger.warning("TCG+ formats %s have no name in the master data; left out", missing)
            return tuple(self._formats[i] for i in ids if i in self._formats)

    def _ensure_formats(self, ids: list[int]) -> None:
        """Read the master data when one of ``ids`` is unknown, outside the lock (the read is retried and can take
        a while): one read at a time, the others needing it wait for that one's end, and those that don't go on."""
        while True:
            with self._lock:
                if not self._unknown(ids) or self._backing_off():
                    return
                reading = self._reading
                mine = reading is None
                if mine:
                    reading = self._reading = threading.Event()
            if not mine:
                reading.wait()
                continue  # its answer, or its failure's back-off, decides whether there is more to read
            try:
                self._read_formats(ids)
            finally:  # also on a bug: the waiting ones must not wait for ever
                with self._lock:
                    self._reading = None
                reading.set()
            return

    def _unknown(self, ids: list[int]) -> bool:
        return any(i not in self._formats and i not in self._unnamed for i in ids)

    def _backing_off(self) -> bool:
        """Whether the master data failed so recently that every detail page asking again would only wait for it."""
        failed = self._master_failed_at
        return failed is not None and time.monotonic() - failed < MASTER_RETRY_S

    def _read_formats(self, wanted: list[int]) -> None:
        """Read the master data (no lock held) and publish what it says, or the failure's back-off, under the lock."""
        try:
            formats = parse_format_names(self._json(MASTER_URL, "master data"))
        except SourceError as ex:
            with self._lock:
                self._master_failed_at = time.monotonic()
            logger.warning("TCG+ format names unreadable, formats left out for %d s: %s", MASTER_RETRY_S, ex)
            return
        with self._lock:
            self._formats = formats
            self._master_failed_at = None
            self._unnamed = (self._unnamed | set(wanted)) - formats.keys()

    def _json(self, url: str, what: str) -> dict[str, Any]:
        text = self._client.fetch(url)
        try:
            body = json.loads(text)["success"]
        except (json.JSONDecodeError, KeyError, TypeError) as ex:
            raise SiteLayoutError(f"TCG+ {what}: unexpected answer ({ex!r})") from ex
        if not isinstance(body, dict):
            raise SiteLayoutError(f"TCG+ {what}: unexpected answer")
        return body


type FormatNames = Callable[[list[int]], tuple[str, ...]]
"""Turns format IDs into names."""


def parse_event_details(body: dict[str, Any], format_names: FormatNames) -> StoreEventDetails:
    """The ``success`` object of an event page. ``format_names`` turns format IDs into names.

    Raises ``SiteLayoutError`` when it has no readable event.
    """
    event = body.get("event")
    if not isinstance(event, dict):
        raise SiteLayoutError("TCG+ event page: no event in the answer")
    try:
        return StoreEventDetails(
            event_id=int(event["id"]),
            status=STATUSES.get(whole_number(event.get("status_id")), EventStatus.UNKNOWN),
            applicants=whole_number(body.get("count_applicants")),
            capacity=None if event.get("is_capacity_hidden") else (whole_number(event.get("max_join_count")) or None),
            full=bool(event.get("is_over_max_join_count")),
            lottery=event.get("is_arriving_first") is False,
            registration_opens_at=moment(event.get("apply_start_datetime")),
            registration_closes_at=moment(event.get("apply_end_datetime")),
            formats=format_names([whole_number(i) for i in event.get("game_format_ids") or [] if whole_number(i)]),
            team_size=max(whole_number(event.get("team_count")), 1),
            conditions=_paragraphs(event.get("participation_condition_by_admin")),
            notes=_paragraphs(event.get("notes")),
            description=_paragraphs(event.get("user_excerpt")),
            phone=clean_text(event.get("phone_number")),
            banner_url=clean_text(event.get("series_header_img_url")),
            identity_check=any(
                bool(event.get(k))
                for k in (
                    "is_mynumber_auth_entry",
                    "is_mynumber_auth_checkin",
                    "event_application_face_recognition_setting",
                    "checkin_face_recognition_setting",
                )
            ),
            at_store_only=bool(event.get("no_use_tcg_plus")),
            changes=_changes(body.get("event_change_log")),
        )
    except (KeyError, TypeError, ValueError) as ex:
        raise SiteLayoutError(f"TCG+ event page: unreadable event ({ex!r})") from ex


def parse_format_names(master: dict[str, Any]) -> dict[int, str]:
    """Format ID → name from the master data; raises ``SiteLayoutError`` when it has no formats."""
    formats = master.get("game_format")
    if not isinstance(formats, dict):
        raise SiteLayoutError("TCG+ master data: no game formats")
    names = {}
    for raw in formats.values():
        if isinstance(raw, dict) and whole_number(raw.get("id")) and clean_text(raw.get("format_name")):
            names[whole_number(raw["id"])] = clean_text(raw["format_name"])
    return names


def _changes(log: Any) -> tuple[LoggedChange, ...]:
    """Every logged field change, oldest first; an entry that can't be read (no time included) is skipped with a
    warning."""
    changes = []
    for entry in log if isinstance(log, list) else []:
        try:
            at = moment(entry["updated_at"])
            if at is None:
                raise ValueError("no updated_at")
            items = entry["value"]
            changes += [
                LoggedChange(
                    at,
                    _field_name(str(i["item_name"])),
                    clean_text(i.get("old_value")),
                    clean_text(i.get("new_value")),
                )
                for i in items
            ]
        except (KeyError, TypeError, ValueError) as ex:
            logger.warning("skipped unreadable TCG+ change log entry: %r", ex)
    return tuple(sorted(changes, key=lambda c: c.at))


def _field_name(item: str) -> str:
    """``startDatetime`` → ``starts_at``; an unknown ``placeName`` → "place name"."""
    return LOGGED_FIELDS.get(item) or key_words(item)


def _paragraphs(value: Any) -> str:
    """Text with its line breaks kept, each line's spaces collapsed and blank runs cut to one empty line."""
    if not value:
        return ""
    lines = [" ".join(line.split()) for line in str(value).replace("\r\n", "\n").split("\n")]
    return re.sub(r"\n{3,}", "\n\n", "\n".join(lines)).strip()
