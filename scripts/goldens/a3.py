#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/15 15:07:19.765207
Revised: 2026/12/15 19:09:10.989739

The differential goldens of batch A3 (``model/stores``, ``platform/tcg-plus`` read side, ``platform/geocode``), read
by ``scripts/rust_goldens.py``.

Each golden runs a Python rule or parser over a corpus (the saved TCG+ answers in ``tests/fixtures``, the texts of
the tests, and a fixed set of generated variants of them: odd types, odd dates, odd amounts) and writes what it
computes, so the Rust port must compute the same: the event list and event page parsers, the master data's format
names, the instants TCG+ writes, the entry fee, the text helpers, Nominatim's fallback queries, the stored and
shown forms of a store event's tracked fields, ``json.loads``'s words for the texts it refuses with what the readers
make of odd answers, and what the geocoder makes of Nominatim's answers (over a local transport: nothing is sent).
Instants are written as microseconds since 1970 (UTC), so nothing depends on the clock of the computer that writes the
golden; the one field shown on this PC's clock is left out.

Numbers past a 64-bit integer and instants after 9999-12-30 22:00 UTC (the last jiff can hold) have a golden of
their own, ``extremes.json``: Python reads them exactly, the Rust port reads a quantity as the nearest 64-bit integer,
an instant as jiff's last whole second, and skips an event (or page) whose ID is past a 64-bit integer; its test
checks each of those against Python's value.

Over the 500-line limit on purpose: each batch has exactly one goldens module (``scripts/goldens/<batch>.py``), and
more than half of this one is corpus data that ruff writes one value per line; its logic is a handful of short
functions, one per golden.
"""

import datetime as dt
import json
import logging
import random
from collections.abc import Callable
from pathlib import Path
from typing import Any
from zoneinfo import ZoneInfo

import httpx

from bounty_board.adapters.nominatim.geocoder import NominatimGeocoder, candidate_queries
from bounty_board.adapters.tcg_plus import details, parser, source
from bounty_board.adapters.tcg_plus.parser import ResponseError
from bounty_board.application.ports.geocoding import GeocodeError
from bounty_board.application.ports.site import SiteLayoutError
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.pricing import Money
from bounty_board.domain.store_event_details import StoreEventDetails
from bounty_board.domain.store_events import STORE_EVENT_FIELDS, StoreEvent, fee_text, shown_value
from bounty_board.i18n import choose

ROOT = Path(__file__).resolve().parent.parent.parent
FIXTURES = ROOT / "tests" / "fixtures"
SEED = 20261215
"""The generated variants are the same on every run: the goldens only change when the Python rules do."""
EPOCH = dt.datetime(1970, 1, 1, tzinfo=dt.UTC)
CAUGHT = (KeyError, TypeError, ValueError, AttributeError, OverflowError)
"""What ``parse_event_list`` catches around one event (``ZoneInfoNotFoundError`` is a ``KeyError``)."""


def _fixture(name: str) -> Any:
    return json.loads((FIXTURES / name).read_text(encoding="utf-8"))


def _us(moment: dt.datetime | None) -> int | None:
    return None if moment is None else (moment - EPOCH) // dt.timedelta(microseconds=1)


def _outcome(run: Callable[[], Any], serialise: Callable[[Any], Any]) -> dict[str, Any]:
    try:
        value = run()
    except CAUGHT as ex:
        return {"error": type(ex).__name__}
    except ArithmeticError as ex:
        return {"error": type(ex).__name__}
    return {"value": serialise(value)}


# ---------------------------------------------------------------- the corpus of JSON values

JUNK: list[Any] = [
    None,
    True,
    False,
    0,
    1,
    -3,
    1.9,
    -0.5,
    1e20,
    "",
    " ",
    "x",
    "12",
    " 7 ",
    "+4",
    "1_000",
    "٣",
    [],
    [1],
    {},
    {"a": 1},
]
NUMBERS = [v for v in JUNK if not isinstance(v, float) or abs(v) < 2**63]
"""Values read as whole numbers: the Rust port's are 64-bit, Python's have no limit (``1e20`` is left out)."""
TEXTS: list[Any] = [
    "Store",
    "  Dragon \n Cards ",
    "　Full　width　",
    "",
    None,
    5,
    0,
    1.5,
    True,
    False,
    ["a", 'b"c', "d'e"],
    {"k": "v"},
]
INSTANTS: list[Any] = [
    "2026-09-18T14:00:00+00:00",
    "2026-09-18T14:00:00",
    "2026-09-18 14:00:00",
    "2026-09-18T14:00",
    "2026-09-18T14",
    "2026-09-18",
    "20260918",
    "20260918T140000",
    "20260918T1400",
    "2026-09-18T14:00:00Z",
    "2026-09-18T14:00:00z",
    "2026-09-18T14:00:00.5+02:00",
    "2026-09-18T14:00:00,25-03:30",
    "2026-09-18T14:00:00.1234567",
    "2026-09-18T14:00:00.123456789+05:45",
    "2026-09-18T14:00:00+0530",
    "2026-09-18T14:00:00+05",
    "2026-09-18T14:00:00+05:30:15",
    "2026-09-18T14:00:00+05:30:15.5",
    "2026-09-18T14:00:00+24:00",
    "2026-09-18T14:00:00+23:59",
    "2026-09-18T14:00:00Z ",
    "2026-09-18T14:00:00+",
    "2026-09-18T14:00:00.",
    "2026-09-18T14:00:00:00",
    "2026-09-18T1400:00",
    "2026-09-18T14:0000",
    "2026-09-18T24:00",
    "2026-09-18T23:60",
    "2026-09-18T23:59:60",
    "2026-09-18X14:00",
    "2026-09-18é14:00",
    "2026-09-18T",
    "2026-09-18T14:00:00 ",
    " 2026-09-18",
    "2026-9-18",
    "2026-09",
    "202609",
    "2026-02-29",
    "2028-02-29",
    "0000-01-01",
    "0001-01-01T00:00:00",
    "9999-12-30T21:59:59.999999",
    "2026-W38",
    "2026-W38-5",
    "2026W385",
    "2026W38",
    "2026-W53-1",
    "2026-W00-1",
    "2026-W38-8",
    "2020-W53-7",
    "2026-W38T14:00",
    "2026W38T14:00",
    "2026-W38-5T14:00",
    "2026-W38-",
    "2026W3851200",
    "2026W38512000",
    "2026-09-18T14:00:00+05:00X",
    "2026-W38-14:00",
    "2026-261",
    "2026-09-18T14:00:00-00:00",
    "2026-09-18T14:00:00−02:00",
    "２０２６-09-18",
    "bad",
    "",
    "Infinity",
    None,
    0,
    5,
    True,
    False,
    [],
    {},
    [1],
]
AMOUNTS: list[Any] = [
    "7.000",
    "0.000",
    "5",
    "12.5",
    "12.345",
    "12.355",
    "0.125",
    "0.135",
    "0.995",
    "9.995",
    "1.995",
    "1e9999999999999",
    "1e-9999999999999",
    "0e999999999",
    "-0",
    "-5",
    "-0.004",
    "-0.005",
    "-0.006",
    "1e2",
    "1E-2",
    "1.5e1",
    " 3 ",
    "\t3.5\n",
    "1_000",
    "1__0",
    "_1",
    "1_",
    "1_.5",
    "+7",
    "٣",
    ".5",
    "5.",
    ".",
    "Infinity",
    "-Infinity",
    "inf",
    "NaN",
    "sNaN",
    "nan",
    "1e999999999",
    "1e999999",
    "92233720368547758",
    "0.00500000000000000000000000000000001",
    "abc",
    "1,5",
    "free",
    "",
    None,
    7,
    0,
    -2,
    12.5,
    0.1,
    7.0,
    1e16,
    True,
    False,
    [1],
    {},
]
CURRENCIES: list[Any] = ["EUR", "eur", "€", "£", "R$", "gbp", " usd ", "$", "straße", "", None, 5, True, ["EUR"]]
GEOS: list[Any] = [
    None,
    {},
    "x",
    [42, -8],
    {"x": 42.231, "y": -8.712},
    {"x": "42.4300", "y": "-8.6440"},
    {"x": " 1_0.5 ", "y": "2"},
    {"x": "?", "y": 1},
    {"x": 0, "y": 0},
    {"x": 0, "y": 1},
    {"x": 95, "y": 1},
    {"x": -90, "y": 180},
    {"x": 90.0001, "y": 0},
    {"x": "nan", "y": 1},
    {"x": "inf", "y": 1},
    {"x": True, "y": False},
    {"x": None, "y": 1},
    {"x": 1},
    {"x": [], "y": 1},
]
ZONES: list[Any] = [
    "Europe/Madrid",
    "UTC",
    "America/New_York",
    "Asia/Kolkata",
    "Etc/GMT+5",
    "Mars/Olympus_Mons",
    "",
    None,
    3,
]
STARTS: list[Any] = [
    "2026-10-10T17:00:00",
    "2026-10-10 17:00",
    "2026-10-10",
    "20261010T170000",
    "2026-10-10T17:00:00+05:00",
    "2026-10-10T17:00:00Z",
    "2026-10-25T02:30:00",
    "2026-10-10T17:00:00.123",
    "2026-W41-6T17:00",
    "bad",
    "",
    None,
    5,
]
FIELDS: dict[str, list[Any]] = {
    "id": [1, "12", " 7 ", "+4", "1_000", "٣", 1.9, True, -3, "x", None, [], "1.0"],
    "organizer_id": [2, "16676", 0, "y", None, 2.5],
    "organizer_name": TEXTS,
    "event_series_title": ["[October 2026] OP Store Tournament Event", "Girls Cup 2026 Vol.1", *TEXTS],
    "start_datetime": STARTS,
    "timezone": ZONES,
    "street_address": ["Rúa do Príncipe 1", "  Calle  Mayor 3 ", "", None, 12],
    "postcode": ["36202", "", None, 36202, 0],
    "city_code": ["Vigo", " Pontevedra ", "", None],
    "event_place_geo": GEOS,
    "place_geo": GEOS,
    "entryFee": AMOUNTS,
    "entry_fee_currency_code": CURRENCIES,
    "max_join_count": [16, "32", 0, -4, "x", None, 1.5, True, [], "1e3"],
    "is_capacity_hidden": [True, False, 0, 1, "", "0", None, []],
    "is_arriving_first": [True, False, 0, None, "false"],
    "apply_start_datetime": INSTANTS,
    "is_canceled": [True, False, 1, 0, "", "no", None],
    "organizer_url": ["https://hobbyport.test", "", None, " https://a.test "],
    "organizer_sns_url": ["https://www.instagram.com/dragon_cards", "", None, 0],
    "event_created_at": INSTANTS,
    "online_flag": ["0", "1", 1, 0, 1.0, True, None, " 1"],
}
BASE = {
    "id": 1,
    "organizer_id": 2,
    "organizer_name": "Store",
    "start_datetime": "2026-10-10T17:00:00",
    "timezone": "Europe/Madrid",
}


def _raw_events() -> list[Any]:
    """The fixture's events, the base event with each value of each field, and random mixes of them."""
    raws: list[Any] = list(_fixture("tcg_plus_events.json")["success"]["event_list"])
    for name, values in FIELDS.items():
        raws += [BASE | {name: value} for value in values]
        raws.append({k: v for k, v in BASE.items() if k != name})
    rng = random.Random(SEED)
    names = list(FIELDS)
    for _ in range(300):
        raw = dict(BASE)
        for name in rng.sample(names, rng.randint(1, len(names))):
            raw[name] = rng.choice(FIELDS[name])
        raws.append(raw)
    return raws + JUNK


# ---------------------------------------------------------------- serialised results


def _event(event: StoreEvent | None) -> Any:
    if event is None:
        return None
    fee, where = event.entry_fee, event.coordinates
    return {
        "id": event.id,
        "store_id": event.store_id,
        "store_name": event.store_name,
        "series": event.series,
        "starts_at": {
            "wall": event.starts_at.replace(tzinfo=None).isoformat(),
            "zone": str(event.starts_at.tzinfo),
            "utc_us": _us(event.starts_at),
        },
        "address": event.address,
        "coordinates": None if where is None else [where.latitude, where.longitude],
        "entry_fee": None if fee is None else [fee.amount_minor, fee.currency],
        "capacity": event.capacity,
        "lottery": event.lottery,
        "registration_opens_at": _us(event.registration_opens_at),
        "cancelled": event.cancelled,
        "store_link": event.store_link,
        "listed_at": _us(event.listed_at),
        "link": event.link,
        "kind": event.kind,
    }


def event_list_golden() -> dict[str, Any]:
    """``parse_event`` over every raw event, and ``parse_event_list`` over whole answers of every shape."""
    payloads: list[Any] = [
        _fixture("tcg_plus_events.json"),
        {},
        [],
        None,
        "x",
        {"success": None},
        {"success": []},
        {"success": "x"},
        {"success": {}},
        {"success": {"event_list": {}}},
        {"success": {"event_list": "x"}},
        {"success": {"event_list": []}},
        {"success": {"event_list": [], "total": "x"}},
        {"success": {"event_list": [], "total": [1]}},
        {"success": {"event_list": [], "total": []}},
        {"success": {"event_list": [], "total": None}},
        {"success": {"event_list": [], "total": 2.7}},
        {"success": {"event_list": [], "total": " 12 "}},
        {"success": {"event_list": [], "total": True}},
        {"success": {"event_list": [], "total": {}}},
        {"success": {"event_list": JUNK, "total": 3}},
    ]

    def listed(result: tuple[list[StoreEvent], int]) -> Any:
        return {"events": [_event(e) for e in result[0]], "total": result[1]}

    def page(payload: Any) -> dict[str, Any]:
        try:
            return {"payload": payload, "value": listed(parser.parse_event_list(payload))}
        except ResponseError:
            return {"payload": payload, "error": "ResponseError"}

    return {
        "events": [{"raw": raw} | _outcome(lambda raw=raw: parser.parse_event(raw), _event) for raw in _raw_events()],
        "pages": [page(payload) for payload in payloads],
        "gap_starts": [_gap_start(zone, wall) for zone, wall in GAP_STARTS],
    }


GAP_STARTS: list[tuple[str, str]] = [
    ("Europe/Madrid", "2026-03-29T02:00:00"),
    ("Europe/Madrid", "2026-03-29T02:30:00"),
    ("Europe/Madrid", "2026-03-29T02:59:59"),
    ("America/New_York", "2026-03-08T02:15:00"),
    ("Australia/Lord_Howe", "2026-10-04T02:15:00"),
    ("Europe/Madrid", "2026-03-29T01:59:59"),
    ("Europe/Madrid", "2026-03-29T03:00:00"),
    ("Europe/Madrid", "2026-10-25T02:30:00"),
]
"""Starts in the hour a change to summer time skips (Lord Howe's skips half an hour), and around it."""


def _gap_start(zone: str, wall: str) -> dict[str, Any]:
    """A start as parsed, and as Python's repository reads it back (the instant, on the store's clock)."""
    event = parser.parse_event(BASE | {"timezone": zone, "start_datetime": wall})
    assert event is not None
    stored = event.starts_at.astimezone(dt.UTC).astimezone(ZoneInfo(zone))
    return {
        "zone": zone,
        "wall": wall,
        "parsed_wall": event.starts_at.replace(tzinfo=None).isoformat(),
        "utc_us": _us(event.starts_at),
        "stored_wall": stored.replace(tzinfo=None).isoformat(),
    }


def values_golden() -> dict[str, Any]:
    """The value helpers: ``moment``, the entry fee, ``clean_text``, ``whole_number``, ``key_words``."""
    keys = [
        "alreadyApplied",
        "already_applied",
        "placeName",
        "startDatetime",
        "ABC",
        "aB",
        "a_b_C",
        "x",
        "",
        "éA",
        "aÉ",
    ]
    return {
        "moments": [{"input": v} | _outcome(lambda v=v: parser.moment(v), _us) for v in INSTANTS],
        "fees": [
            {"amount": a, "currency": c} | _outcome(lambda a=a, c=c: parser._fee(a, c), _money)
            for a in AMOUNTS
            for c in ("EUR", "€", "", "straße")
        ]
        + [{"amount": "5", "currency": c} | _outcome(lambda c=c: parser._fee("5", c), _money) for c in CURRENCIES],
        "clean_texts": [{"value": v, "text": parser.clean_text(v)} for v in TEXTS + JUNK],
        "whole_numbers": [
            {"value": v, "number": parser.whole_number(v)} for v in [*NUMBERS, "-12", " +3 ", "1_0", "3.0"]
        ],
        "key_words": [{"key": k, "words": parser.key_words(k)} for k in keys],
    }


def _money(fee: Money | None) -> Any:
    return None if fee is None else [fee.amount_minor, fee.currency]


# ---------------------------------------------------------------- event pages

STATUS_IDS: list[Any] = [11, "21", 31, 51, 61, 99, None, "x", 11.0, True]
DETAIL_FIELDS: dict[str, list[Any]] = {
    "id": [5, "6", "x", None, 1.5],
    "status_id": STATUS_IDS,
    "max_join_count": [16, "8", 0, None, "x", -2],
    "is_capacity_hidden": [True, False, 1, None],
    "is_over_max_join_count": [True, False, 1, "", None],
    "is_arriving_first": [True, False, None, 0],
    "apply_start_datetime": INSTANTS[:12] + ["bad", "", None, 0],
    "apply_end_datetime": ["2026-10-19T15:00:00+00:00", "2026-10-19", None, "bad"],
    "game_format_ids": [[226], [226, "x", None, "227"], [], None, "226", [0, -1, 1.5, True], {"a": 1}, 5],
    "team_count": [1, "3", 0, -2, None, "x"],
    "participation_condition_by_admin": ["a\r\n\r\n\r\nb", "  x  ", None, "", 5, "\n\n x \n\n"],
    "notes": ["Doors open at 17:00.\n\n\n\nBring sleeves.", "a 　 b\r\nc", None, [1]],
    "user_excerpt": ["line\nline", None, "\t"],
    "phone_number": ["986 000 000", " 1 ", None, 986],
    "series_header_img_url": ["https://files.test/banner.png", None, ""],
    "is_mynumber_auth_entry": [1, 0, None],
    "is_mynumber_auth_checkin": [True, False],
    "event_application_face_recognition_setting": [1, "0", ""],
    "checkin_face_recognition_setting": [1, 0],
    "no_use_tcg_plus": [True, 0, None],
}
CHANGE_LOGS: list[Any] = [
    None,
    {"x": 1},
    "x",
    [],
    [{"value": []}],
    [{"updated_at": "bad", "value": []}],
    [{"updated_at": None, "value": [{"item_name": "maxJoinCount"}]}],
    [{"updated_at": "", "value": [{"item_name": "maxJoinCount"}]}],
    [{"updated_at": "2026-10-01T10:00:00+00:00", "value": [{"old_value": "no name"}]}],
    [{"updated_at": "2026-10-01T10:00:00+00:00", "value": None}],
    [{"updated_at": "2026-10-01T10:00:00+00:00", "value": "ab"}],
    [{"updated_at": "2026-10-01T10:00:00+00:00", "value": ["x"]}],
    [{"updated_at": "2026-10-01T10:00:00+00:00", "value": {"item_name": "x"}}],
    [{"updated_at": "2026-10-01T10:00:00+00:00", "value": {}}],
    [{"updated_at": "2026-10-01T10:00:00+00:00", "value": ""}],
    ["x", None, 5],
    [
        {"updated_at": "2026-10-02T10:00:00+00:00", "value": [{"item_name": "maxJoinCount", "old_value": 16}]},
        {"updated_at": "2026-10-01T10:00:00+00:00", "value": [{"item_name": "applyEndDatetime", "new_value": "x"}]},
        {"updated_at": "2026-10-03T10:00:00+00:00", "value": [{"item_name": "event_title", "old_value": "a"}]},
        {"updated_at": "2026-10-01T10:00:00+00:00", "value": [{"item_name": "placeName", "old_value": " a  b "}]},
        {"updated_at": "2026-10-01T10:00", "value": [{"item_name": 5, "new_value": 1.5}, {"item_name": "endDate"}]},
        {"updated_at": "2026-10-01T09:00:00-02:00", "value": [{"item_name": "streetAddress", "new_value": True}]},
    ],
    [
        {"updated_at": "2026-10-01T10:00:00+00:00", "value": [{"item_name": n}]}
        for n in [*details.LOGGED_FIELDS, "fooBarBaz", "foo_bar", "URLValue", ""]
    ],
]


def _details(d: StoreEventDetails) -> Any:
    return {
        "event_id": d.event_id,
        "status": d.status.value,
        "applicants": d.applicants,
        "capacity": d.capacity,
        "full": d.full,
        "lottery": d.lottery,
        "registration_opens_at": _us(d.registration_opens_at),
        "registration_closes_at": _us(d.registration_closes_at),
        "formats": list(d.formats),
        "team_size": d.team_size,
        "conditions": d.conditions,
        "notes": d.notes,
        "description": d.description,
        "phone": d.phone,
        "banner_url": d.banner_url,
        "identity_check": d.identity_check,
        "at_store_only": d.at_store_only,
        "changes": [[_us(c.at), c.field, c.old, c.new] for c in d.changes],
        "places_left": d.places_left,
    }


def _page_bodies() -> list[Any]:
    real = _fixture("tcg_plus_event.json")["success"]
    bodies: list[Any] = [real, {}, {"event": None}, {"event": []}, {"event": "x"}, {"event": {}}]
    base = {"event": {"id": 5}}
    for name, values in DETAIL_FIELDS.items():
        bodies += [{"event": {"id": 5, name: value}} for value in values]
    for count in [7, "12", None, "x", 2.5, -1]:
        bodies.append(base | {"count_applicants": count})
    bodies += [base | {"event_change_log": log} for log in CHANGE_LOGS]
    rng = random.Random(SEED + 1)
    names = list(DETAIL_FIELDS)
    for _ in range(150):
        event = {"id": 5}
        for name in rng.sample(names, rng.randint(1, len(names))):
            event[name] = rng.choice(DETAIL_FIELDS[name])
        bodies.append({
            "event": event,
            "count_applicants": rng.choice([3, "4", None]),
            "event_change_log": rng.choice(CHANGE_LOGS),
        })
    return bodies


def event_page_golden() -> dict[str, Any]:
    """``parse_event_details`` over the saved page and variants (the format names are "format <id>", and the IDs
    asked for are kept), and ``parse_format_names`` over the saved master data and odd ones."""
    pages = []
    for body in _page_bodies():
        asked: list[list[int]] = []

        def names(ids: list[int], asked: list[list[int]] = asked) -> tuple[str, ...]:
            asked.append(list(ids))
            return tuple(f"format {i}" for i in ids)

        try:
            pages.append({"body": body, "value": _details(details.parse_event_details(body, names)), "asked": asked})
        except SiteLayoutError:
            pages.append({"body": body, "error": "SiteLayoutError", "asked": asked})
    masters: list[Any] = [
        _fixture("tcg_plus_masterdata.json")["success"],
        {},
        {"game_format": []},
        {"game_format": "x"},
        {"game_format": {}},
        {"game_format": {"1": {"id": 1, "format_name": "A"}, "2": {"format_name": "B"}, "3": {"id": 3}, "4": "x"}},
        {"game_format": {"1": {"id": "7", "format_name": "  Spaced   name "}, "2": {"id": 0, "format_name": "Zero"}}},
        {"game_format": {"1": {"id": 2.9, "format_name": 5}, "2": {"id": True, "format_name": ""}, "3": None}},
    ]

    def master(raw: Any) -> dict[str, Any]:
        try:
            return {"master": raw, "names": [[k, v] for k, v in sorted(details.parse_format_names(raw).items())]}
        except SiteLayoutError:
            return {"master": raw, "error": "SiteLayoutError"}

    paragraphs = [
        None,
        "",
        "  one   line  ",
        "a\r\nb",
        "a\n\n\n\n b",
        "\n\na\n\n",
        "a\r\r\nb",
        "x　　y\n \n \n z",
        5,
        ["a"],
    ]
    return {
        "pages": pages,
        "masters": [master(raw) for raw in masters],
        "paragraphs": [{"value": v, "text": details._paragraphs(v)} for v in paragraphs],
    }


# ---------------------------------------------------------------- Nominatim's fallback queries


def candidate_queries_golden() -> list[dict[str, Any]]:
    venues = [
        "Hall, Street 1, Elx, Spain",
        "Vigo, Spain",
        "",
        " , ,",
        "Niagara Falls Convention Centre - Peller Estates Ballroom ABCD",
        "Oklahoma City Convention Center Exhibit Hall D",
        "Hilton Ballroom 3, Leeds, UK",
        "Grand Hotel Salon B",
        "Hallmark Centre, Leeds, UK",
        "IFA. Feria Alicante., Elx., Spain.",
        "Exhibition Hall 4, Messe, Essen, Germany",
        "Suite 200 - Floor 2, A Street, Town, Country",
        "Hotel ROOM 5, Paris, France",
        "Big Salon, Room 3, Hall A, City, Land",
        "A　Hall, B, C",
        "Expo Exhibit Hall",
        "X -  Y - Z, Rome, Italy",
        "Salon",
        "The Hall",
    ]
    rng = random.Random(SEED + 2)
    words = ["Hall", "Expo", "Room 2", "Centre", "-", "Suite", "Elx", "Spain", "salon", "Exhibition", ",", " ", "."]
    venues += [
        "".join(rng.choice(words) + rng.choice([" ", ", ", ""]) for _ in range(rng.randint(1, 7))) for _ in range(60)
    ]
    return [{"venue": v, "queries": candidate_queries(v)} for v in venues]


# ---------------------------------------------------------------- store events' tracked fields

MADRID = ZoneInfo("Europe/Madrid")


def _store_event(**changes: Any) -> StoreEvent:
    values: dict[str, Any] = {
        "id": 101,
        "store_id": 7,
        "store_name": "Dragon Cards",
        "series": "[October 2026] OP Store Tournament Event",
        "starts_at": dt.datetime(2026, 10, 10, 17, 0, tzinfo=MADRID),
        "address": "Rúa do Príncipe 1, 36202 Vigo",
        "coordinates": Coordinates(42.2310, -8.7120),
        "entry_fee": Money(500, "EUR"),
        "capacity": 16,
        "lottery": False,
        "registration_opens_at": None,
    }
    return StoreEvent(**(values | changes))


def store_event_fields_golden() -> dict[str, Any]:
    """Each tracked field's stored form (but the registration opening, shown on this PC's clock), the entry fee
    as shown, and stored values as shown in English."""
    starts = [
        dt.datetime(2026, 10, 10, 17, 0, tzinfo=MADRID),
        dt.datetime(2026, 1, 1, 0, 5, tzinfo=ZoneInfo("Asia/Tokyo")),
        dt.datetime(2026, 12, 31, 23, 59, tzinfo=ZoneInfo("America/New_York")),
        dt.datetime(2026, 2, 28, 9, 0, tzinfo=dt.UTC),
        dt.datetime(2026, 3, 1, 9, 0, tzinfo=dt.timezone(dt.timedelta(hours=5, minutes=30))),
        dt.datetime(5, 6, 7, 8, 9, tzinfo=dt.UTC),
    ]
    fees = [
        None,
        Money(0, "EUR"),
        Money(700, "EUR"),
        Money(550, "GBP"),
        Money(1234567, "SEK"),
        Money(100, "$"),
        Money(-50, "EUR"),
    ]
    events = [_store_event(starts_at=s) for s in starts]
    events += [_store_event(entry_fee=f) for f in fees]
    events += [
        _store_event(capacity=None, lottery=True, cancelled=True, address="", series="Girls Cup"),
        _store_event(capacity=0),
    ]
    tracked = [name for name in STORE_EVENT_FIELDS if name != "registration_opens_at"]
    stored = [
        "Sat 10 Oct 2026 17:00",
        "Sun 10 Oct 2026 17:00",
        "Sat 10 Okt 2026 17:00",
        "Sat 10 Oct 2026",
        "Sat 10 Oct 2026 17:00:00",
        "Fri 2 Jan 2026 7:5",
        "Sat 31 Feb 2026 17:00",
        "Sat 10 Oct 2026 25:00",
        "Sat +10 Oct 2026 1_7:00",
        "Sat 10 Oct 2026 -1:00",
        "Sat  10 Oct 2026 17:00",
        "Sat 10 Oct 10000 17:00",
        "Sat 10 Oct ٢٠٢٦ 17:00",
        "Free",
        "free",
        "yes",
        "no",
        "",
        "€5",
    ]
    names = ["starts_at", "registration_opens_at", "entry_fee", "lottery", "cancelled", "capacity", "address", "series"]
    choose("en")
    return {
        "events": [
            {name: STORE_EVENT_FIELDS[name](e) for name in tracked} | {"fee_text": fee_text(e.entry_fee)}
            for e in events
        ],
        "inputs": [
            {
                "starts_at": [e.starts_at.replace(tzinfo=None).isoformat(), str(e.starts_at.tzinfo)],
                "fee": _money(e.entry_fee),
                "capacity": e.capacity,
                "lottery": e.lottery,
                "cancelled": e.cancelled,
                "address": e.address,
                "series": e.series,
            }
            for e in events
        ],
        "shown": [{"name": n, "stored": s, "shown": shown_value(n, s)} for n in names for s in stored],
    }


BIG: list[Any] = [
    2**63 - 1,
    2**63,
    -(2**63) - 1,
    2**64 + 1,
    10**30,
    -(10**30),
    1e20,
    -1e20,
    "99999999999999999999",
    " -99_999999999999999999 ",
]
"""Whole numbers past a 64-bit integer (and its largest), as numbers, floats and text."""
LATE: list[Any] = [
    "9999-12-30T22:00:00",
    "9999-12-30T22:00:01",
    "9999-12-31T23:59:59",
    "9999-12-31T00:00:00+00:00",
    "9999-12-31T12:00:00+05:00",
    "9999-12-31T23:59:59.999999-05:00",
    "9999-12-31T12:00:00+23:00",
    "9999-12-31T20:00:00+23:59",
    "9999-12-31T23:59:59+23:59:59.999999",
]
"""Instants around and after jiff's last one."""


def _numbers(read: Callable[[], Any]) -> dict[str, Any]:
    """What Python reads, with an int or a ``datetime`` as a number (microseconds since 1970 for a datetime)."""
    return _outcome(read, lambda v: _us(v) if isinstance(v, dt.datetime) else v)


def _page_cases() -> list[dict[str, Any]]:
    """One field of an event page at a time: ``(where, field, values, read)``."""
    fields = [
        ("event", "id", BIG, lambda d: d.event_id),
        ("event", "status_id", BIG, lambda d: d.status.value),
        ("event", "max_join_count", BIG, lambda d: d.capacity),
        ("event", "team_count", BIG, lambda d: d.team_size),
        ("body", "count_applicants", BIG, lambda d: d.applicants),
        ("event", "apply_start_datetime", LATE, lambda d: d.registration_opens_at),
        ("event", "apply_end_datetime", LATE, lambda d: d.registration_closes_at),
        ("log", "updated_at", LATE, lambda d: [_us(c.at) for c in d.changes]),
        ("event", "game_format_ids", [[v] for v in BIG], lambda d: list(d.formats)),
    ]
    cases = []
    for where, field, values, read in fields:
        for value in values:
            body: dict[str, Any] = {"event": {"id": 5}}
            if where == "event":
                body["event"][field] = value
            elif where == "body":
                body[field] = value
            else:
                body["event_change_log"] = [{"updated_at": value, "value": [{"item_name": "place_name"}]}]

            def run(body: dict[str, Any] = body, read: Callable[[Any], Any] = read) -> Any:
                return read(details.parse_event_details(body, lambda ids: tuple(f"format {i}" for i in ids)))

            cases.append({"field": field, "body": body} | _numbers(run))
    return cases


def extremes_golden() -> dict[str, Any]:
    """What Python reads from numbers past a 64-bit integer and instants past jiff's last one, one field at a
    time: in an event of the list, an event page, a whole number, a time, and the list's total."""
    event_fields = [
        ("id", BIG, lambda e: e.id),
        ("organizer_id", BIG, lambda e: e.store_id),
        ("max_join_count", BIG, lambda e: e.capacity),
        ("start_datetime", LATE, lambda e: e.starts_at),
        ("apply_start_datetime", LATE, lambda e: e.registration_opens_at),
        ("event_created_at", LATE, lambda e: e.listed_at),
    ]
    return {
        "base": BASE,
        "events": [
            {"field": f, "input": v} | _numbers(lambda f=f, v=v, r=r: r(parser.parse_event(BASE | {f: v})))
            for f, values, r in event_fields
            for v in values
        ],
        "pages": _page_cases(),
        "whole_numbers": [{"input": v} | _numbers(lambda v=v: parser.whole_number(v)) for v in BIG],
        "moments": [{"input": v} | _numbers(lambda v=v: parser.moment(v)) for v in LATE],
        "masters": [
            {"input": v}
            | _numbers(
                lambda v=v: sorted(
                    details.parse_format_names({"game_format": {"1": {"id": v, "format_name": "A"}}}).items()
                )
            )
            for v in BIG
        ],
        "totals": [
            {"input": v} | _numbers(lambda v=v: parser.parse_event_list({"success": {"event_list": [], "total": v}})[1])
            for v in BIG
        ],
    }


# ---------------------------------------------------------------- numbers only Python's JSON reads

NON_FINITE = ["NaN", "Infinity", "-Infinity", "1e400", "-1e400", "-0.0e999"]
"""JSON tokens Python reads as floats that are not finite (the last is a plain zero), and serde_json refuses."""
LONG = ["123456789012345678901234567890", "-123456789012345678901234567890", "18446744073709551616"]
"""Integers past a 64-bit one, which Python reads exactly."""
HUGE = ["123456789012345678901234567890", "1" + "0" * 400, "-" + "9" * 309]
"""Integers as coordinates: one a float holds, and ones past the largest float (Python's ``float()`` overflows)."""
LOOK_ALIKES = ['"NaN"', '"-Infinity 1e400"', '"a \\" NaN \\\\"', '"Infinity\\u0022 1e400"']
"""Strings that only look like those numbers (an escaped quote inside), which stay text."""
EVENT_NUMBER_FIELDS = [
    "id",
    "organizer_id",
    "organizer_name",
    "event_series_title",
    "start_datetime",
    "timezone",
    "street_address",
    "postcode",
    "city_code",
    "entryFee",
    "entry_fee_currency_code",
    "max_join_count",
    "is_capacity_hidden",
    "is_arriving_first",
    "apply_start_datetime",
    "is_canceled",
    "organizer_url",
    "organizer_sns_url",
    "event_created_at",
    "online_flag",
]
TEXT_FIELDS = ["organizer_name", "event_series_title", "street_address", "postcode", "city_code", "organizer_url"]
"""The fields an integer of any length is only shown in (as an identifier or a count it is past what Rust holds)."""
PAGE_NUMBER_FIELDS = [
    ("event", "id"),
    ("event", "status_id"),
    ("event", "max_join_count"),
    ("event", "team_count"),
    ("event", "game_format_ids"),
    ("event", "is_over_max_join_count"),
    ("event", "apply_start_datetime"),
    ("event", "notes"),
    ("event", "phone_number"),
    ("body", "count_applicants"),
    ("log", "updated_at"),
    ("log", "value"),
    ("item", "item_name"),
    ("item", "old_value"),
]


def _with(template: Any, token: str) -> str:
    """``template`` as JSON text, its ``"@"`` written as the bare ``token``."""
    return json.dumps(template).replace('"@"', token)


def _page_template(where: str, field: str) -> Any:
    body: dict[str, Any] = {"event": {"id": 5}}
    if where == "event":
        body["event"][field] = "@"
    elif where == "body":
        body[field] = "@"
    elif where == "log":
        body["event_change_log"] = [{"updated_at": "2026-10-01T10:00:00+00:00", "value": []} | {field: "@"}]
    else:
        body["event_change_log"] = [{"updated_at": "2026-10-01T10:00:00+00:00", "value": [{field: "@"}]}]
    return {"success": body}


def json_numbers_golden() -> dict[str, Any]:
    """Answers as text with numbers only Python's ``json.loads`` reads (``NaN``, the infinities, a float past the
    largest, an integer of any length) and look-alike strings: in each field of an event of the list, in the list
    itself, in each field of an event page and in the master data; and each such value read on its own."""
    tokens = NON_FINITE + LOOK_ALIKES
    # a time zone named with a quote is an OSError on Windows (a file name), which Python never caught
    events = [(f, t) for f in EVENT_NUMBER_FIELDS for t in tokens if f != "timezone" or t in NON_FINITE]
    events += [(field, token) for field in TEXT_FIELDS for token in LONG]
    places = [{"x": "@", "y": 1}, {"x": 1, "y": "@"}, {"x": "north", "y": "@"}, {"y": "@"}]
    events += [("event_place_geo", _with(BASE | {"event_place_geo": p}, t)) for p in places for t in NON_FINITE + HUGE]
    events += [("event_place_geo", _with(BASE | {"place_geo": p}, t)) for p in places for t in NON_FINITE + HUGE]
    lists = [_with(template, t) for t in NON_FINITE + LONG for template in ("@", {"success": "@"})]
    lists += [_with({"success": {"event_list": "@", "total": 1}}, t) for t in NON_FINITE]
    lists += [_with({"success": {"event_list": [], "total": "@"}}, t) for t in NON_FINITE + LOOK_ALIKES]
    pages = [_with(_page_template(w, f), t) for w, f in PAGE_NUMBER_FIELDS for t in tokens]
    pages += [_with({"success": {"event": {"id": 5, "game_format_ids": ["@", 7]}}}, t) for t in NON_FINITE]
    pages += [_with(template, t) for template in ORDER_TEMPLATES for t in NON_FINITE]
    masters = [
        _with({"game_format": {"1": {"id": "@", "format_name": "A"}, "2": {"id": 2, "format_name": "@"}}}, t)
        for t in tokens
    ]

    def named(text: str) -> Any:
        return [[k, v] for k, v in sorted(details.parse_format_names(json.loads(text)).items())]

    return {
        "events": [
            {"text": text} | _outcome(lambda text=text: parser.parse_event(json.loads(text)), _event)
            for field, token in events
            for text in [token if field == "event_place_geo" else _with(BASE | {field: "@"}, token)]
        ],
        "lists": [
            {"text": t}
            | _outcome(
                lambda t=t: parser.parse_event_list(json.loads(t)),
                lambda r: {"events": [_event(e) for e in r[0]], "total": r[1]},
            )
            for t in lists
        ],
        "pages": [_page_outcome(t) for t in pages],
        "masters": [{"text": t} | _outcome(lambda t=t: named(t), lambda n: n) for t in masters],
        "values": [
            {
                "token": t,
                "str": str(json.loads(t)),
                "repr": repr(json.loads(t)),
                "whole_number": _outcome(lambda t=t: parser.whole_number(json.loads(t)), lambda n: n),
                "float": _outcome(lambda t=t: repr(float(json.loads(t))), lambda f: f),
            }
            for t in NON_FINITE + LONG + LOOK_ALIKES
        ],
    }


ORDER_TEMPLATES: list[Any] = [
    {"success": {"event": {"id": 5, "is_capacity_hidden": True, "max_join_count": "@"}}},
    {"success": {"event": {"id": 5, "is_capacity_hidden": 1, "max_join_count": "@", "team_count": 2}}},
    {"success": {"count_applicants": "@", "event": {"id": 5, "game_format_ids": [7]}}},
    {"success": {"count_applicants": "@", "event": {"id": 5, "max_join_count": "@"}}},
    {"success": {"event": {"id": 5, "max_join_count": "@", "apply_start_datetime": "not a time"}}},
    {"success": {"event": {"id": 5, "status_id": "@", "max_join_count": "@"}}},
    {"success": {"event": {"id": 5, "team_count": "@", "game_format_ids": [7]}}},
]
"""Pages whose unreadable fields show the order Python reads them in: a hidden capacity's maximum is never read,
and the formats are named (which can read the master data) only once the fields before them were read."""


def _page_outcome(text: str) -> dict[str, Any]:
    """An event page read from its text: its details, or the error's text (``str()`` of the layout error, the
    ``repr`` of one ``parse_event_details`` let through); and the format IDs it asked names for, call by call."""
    asked: list[list[int]] = []

    def names(ids: list[int]) -> tuple[str, ...]:
        asked.append(list(ids))
        return tuple(f"format {i}" for i in ids)

    body = json.loads(text)["success"]
    try:
        out = {"value": _details(details.parse_event_details(body, names))}
    except SiteLayoutError as ex:
        out = {"error": "SiteLayoutError", "message": str(ex)}
    except (*CAUGHT, ArithmeticError) as ex:
        out = {"error": type(ex).__name__, "message": repr(ex)}
    return {"text": text} | out | {"asked": asked}


# ---------------------------------------------------------------- refused JSON and odd answers

JSON_REFUSED = [
    "",
    " ",
    "x",
    "{",
    '{"a"',
    '{"a":',
    '{"a":1',
    '{"a":1,',
    '{"a":1,}',
    "{,}",
    '{"a" 1}',
    '{"a":1 "b":2}',
    "[",
    "[1",
    "[1,",
    "[1,]",
    "[1 2]",
    "[,]",
    '"abc',
    '"a\\',
    '"a\\x"',
    '"a\\u12"',
    '"a\\u12',
    '"a\\u12G4"',
    '"a\x01"',
    "\ufeff{}",
    "{} x",
    "1 2",
    "-",
    "-x",
    "-Inf",
    "nul",
    "tru",
    "True",
    "01",
    "1.",
    "1e",
    "1e+",
    "1.e5",
    "\n\n  x",
    'é"x',
    '"é\x02"',
    "[1,\n 2,\n x]",
    '"\\ud800\\u12"',
    '"\\ud800\\uZZZZ"',
    '"\\ud83d\\ude00" x',
    '"\\ud800\\u0041" x',
    "[[], [ ], {}, { }] x",
    '{"a": [ ]} x',
    '"\\u"',
    '"\\uabc"',
    '{"a":1}}',
    '{"a" :  ',
    "[ ",
    "{  ",
    '{"\\q":1}',
    "[1]x",
    "NaNx",
    "-Infinityx",
    "{1:2}",
    '["a\\"]',
    '"\\',
    '"\\u1234',
    "😀 [1]",
    '["😀", x]',
    "[1]\r\n\t ",
    "\t[1] \n",
    '{"a": [1, {"b": nul}]}',
    "[" * 200 + "1" + "]" * 199,
    "<html>Service unavailable</html>",
]
"""Texts Python's ``json.loads`` refuses (and a few it reads), each pointing at one of its checks."""

DOCUMENT = (
    '{\n  "success": {\n    "event": {"id": 5, "title": "Tienda «Ñ» 😀", "fee": -1.5e3, "flags": [true, false, null],\n'
    '      "notes": "a \\"quoted\\" \\u00e9 \\ud83d\\ude00 line\\nbreak", "max": NaN},\n'
    '    "count_applicants": 12\n  }\n}'
)
"""A small answer with every kind of value, nested, on several lines, with text past ASCII: the generated
variants below cut, break and pad it."""

JUNK_CHARS = ["x", ",", ":", '"', "\\", "\x01", "}", "]", "{", "[", " ", "\n", "é", "-", "0", ".", "e", "N", "😀"]


def _refused_texts() -> list[str]:
    rng = random.Random(SEED + 7)
    texts = list(JSON_REFUSED) + [DOCUMENT]
    for _ in range(60):
        texts.append(DOCUMENT[: rng.randrange(len(DOCUMENT))])
    for _ in range(80):
        at = rng.randrange(len(DOCUMENT))
        texts.append(DOCUMENT[:at] + rng.choice(JUNK_CHARS) + DOCUMENT[at:])
    for _ in range(60):
        at = rng.randrange(len(DOCUMENT))
        texts.append(DOCUMENT[:at] + DOCUMENT[at + 1 :])
    return [t for t in texts if _holdable(t)]


def _holdable(text: str) -> bool:
    """Whether a Rust string can hold what Python reads from ``text``: Python reads a lone surrogate escape, a
    Rust string can't hold one, so serde_json refuses it in its own words (docs/design-decisions.md)."""
    try:
        json.dumps(json.loads(text), ensure_ascii=False).encode("utf-8")
    except json.JSONDecodeError:
        return True
    except UnicodeEncodeError:
        return False
    return True


class _Answers:
    """A site client whose every page is one text."""

    def __init__(self, text: str) -> None:
        self.text = text

    def fetch(self, url: str) -> str:
        return self.text


ANSWERS = ["[]", '"ab"', "5", "null", "true", "1.5", "NaN", "1e400", "1" * 30, "{}", '{"success": 5}']
ANSWERS += ['{"success": {}}', '{"success": []}', '{"success": {"event_list": [], "total": 0}}', '{"error": "x"}']


def _layout_error(read: Callable[[], Any]) -> str | None:
    try:
        read()
    except SiteLayoutError as ex:
        return str(ex)
    return None


def json_errors_golden() -> dict[str, Any]:
    """``str()`` of the ``JSONDecodeError`` Python raises for each text (``None`` when it reads it), and the layout
    error the event page reader (``_json``) and the event search (``_page``) make of odd answers."""
    texts = _refused_texts()

    def refused(text: str) -> str | None:
        try:
            json.loads(text)
        except json.JSONDecodeError as ex:
            return str(ex)
        return None

    answers = JSON_REFUSED[:24] + ANSWERS
    return {
        "decode": [{"text": t, "error": refused(t)} for t in texts],
        "page_answers": [
            {
                "text": t,
                "error": _layout_error(lambda t=t: details.TcgPlusEventDetails(_Answers(t))._json("u", "event 5")),
            }
            for t in answers
        ],
        "search_answers": [
            {"text": t, "error": _layout_error(lambda t=t: source.TcgPlusEvents(_Answers(t))._page({}))}
            for t in answers
        ],
    }


# ---------------------------------------------------------------- Nominatim's answers

_PLACE = '"lat": "1", "lon": "2"'
NOMINATIM_ANSWERS = [
    "[]",
    "{}",
    '""',
    "0",
    "null",
    "false",
    '{"error": {"code": 400, "message": "bad"}}',
    '[{"lon": "1"}]',
    '[{"lat": "1"}]',
    '[{"lat": "north", "lon": "1"}]',
    '[{"lat": null, "lon": "1"}]',
    '[{"lat": true, "lon": false}]',
    '[{"lat": [], "lon": 1}]',
    '[{"lat": {}, "lon": 1}]',
    '[{"lat": " 2.5 ", "lon": "1e400"}]',
    '[{"lat": "nan", "lon": "-Infinity"}]',
    '["not an object"]',
    '"a text"',
    "5",
    "5.5",
    "true",
    "[[1]]",
    "[1]",
    "[null]",
    "[true]",
    "[NaN]",
    "NaN",
    "-Infinity",
    "1" * 30,
    f'[{{{_PLACE}, "address": "Spain"}}]',
    f'[{{{_PLACE}, "address": [1]}}]',
    f'[{{{_PLACE}, "address": 5}}]',
    f'[{{{_PLACE}, "address": NaN}}]',
    f'[{{{_PLACE}, "address": {{"country_code": null}}}}]',
    f'[{{{_PLACE}, "address": {{"country_code": 5}}}}]',
    f'[{{{_PLACE}, "address": {{}}}}]',
    f'[{{{_PLACE}, "address": ""}}]',
    f'[{{{_PLACE}, "address": {{"country_code": "es"}}}}, 5]',
    f'[{{{_PLACE}, "address": {{"country_code": "ß"}}}}]',
    '[{"lat": NaN, "lon": Infinity, "address": {"country_code": "es"}}]',
    '[{"lat": 1, "lon": 1e400}]',
    '[{"lat": 1, "lon": 1' + "0" * 400 + "}]",
    "not json",
    "",
    "[",
    "[1,]",
    '{"a": 1} x',
    "\ufeff[]",
    f"\ufeff[{{{_PLACE}}}]",
    "\ufeffnot json",
    "\ufeff\ufeff[]",
]
"""Bodies of a 200 answer from Nominatim: places, odd places, odd answers and texts that are not JSON."""


NOMINATIM_BYTES = [
    b"[\xff]",
    b"\xef\xbb\xbf[\xff]",
    b"[\xe2\x82]",
    b"[\xe2]",
    b"[\xe2(\xa1]",
    b"[\xf0\x90(]",
    b"[1]\xe2\x82",
    b"[1]\xe2",
    b"[\xc0\x80]",
    b"[\xf4\x90\x80\x80]",
    b'"\xe0\x80"',
    b"\xe2\x82",
    b"[\xf0\x9f\x98]",
    b"[\x80]",
    b"\xef\xbb\xbf",
]
"""Bodies that are not UTF-8 (an encoded surrogate, which Python's ``surrogatepass`` reads and a Rust string can't
hold, left out: docs/design-decisions.md)."""


def _nominatim(content: bytes) -> dict[str, Any]:
    """What ``_search`` makes of ``content``: the place (coordinates as Python's ``repr``), the error's text, or
    the one it let through; and its warnings."""
    transport = httpx.MockTransport(lambda request: httpx.Response(200, content=content))
    with httpx.Client(transport=transport) as client:
        return {"body_hex": content.hex()} | _searched(NominatimGeocoder(client, min_interval_s=0))


def _searched(geocoder: NominatimGeocoder) -> dict[str, Any]:
    logged: list[str] = []
    handler = logging.Handler(logging.WARNING)
    handler.emit = lambda record: logged.append(record.getMessage())  # type: ignore[method-assign]
    log = logging.getLogger("bounty_board.adapters.nominatim.geocoder")
    log.addHandler(handler)
    log.setLevel(logging.WARNING)
    log.propagate = False  # caught here, not shown while the goldens are written
    try:
        place = geocoder._search("Vigo")
        out: dict[str, Any] = {
            "place": None
            if place is None
            else [repr(place.coordinates.latitude), repr(place.coordinates.longitude), place.country]
        }
    except GeocodeError as ex:
        out = {"error": str(ex)}
    except ArithmeticError as ex:
        out = {"escaped": f"{type(ex).__name__}: {ex}"}
    finally:
        log.removeHandler(handler)
        log.setLevel(logging.NOTSET)
        log.propagate = True
    return out | {"logged": logged}


def nominatim_answers_golden() -> list[dict[str, Any]]:
    """Nominatim's answers as the Python geocoder read them (a local transport: no request leaves the PC)."""
    as_text = [{"body": body} | _nominatim(body.encode("utf-8")) for body in NOMINATIM_ANSWERS]
    return as_text + [_nominatim(content) for content in NOMINATIM_BYTES]


logging.getLogger("bounty_board").setLevel(logging.CRITICAL)  # the parsers' warnings about the junk are expected
logging.getLogger("httpx").setLevel(logging.WARNING)  # a line per request to the local transport

GOLDENS: dict[Path, Callable[[], Any]] = {
    Path("crates/platform/tcg-plus/goldens/event_list.json"): event_list_golden,
    Path("crates/platform/tcg-plus/goldens/values.json"): values_golden,
    Path("crates/platform/tcg-plus/goldens/event_page.json"): event_page_golden,
    Path("crates/platform/geocode/goldens/candidate_queries.json"): candidate_queries_golden,
    Path("crates/model/stores/goldens/store_event_fields.json"): store_event_fields_golden,
    Path("crates/platform/tcg-plus/goldens/extremes.json"): extremes_golden,
    Path("crates/platform/tcg-plus/goldens/json_numbers.json"): json_numbers_golden,
    Path("crates/platform/tcg-plus/goldens/json_errors.json"): json_errors_golden,
    Path("crates/platform/geocode/goldens/nominatim_answers.json"): nominatim_answers_golden,
}
