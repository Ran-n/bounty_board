#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/15 12:57:05.414442
Revised: 2026/12/20 00:29:12.908722

The differential goldens of batch A0 (``model/core``, ``model/settings``), read by ``scripts/rust_goldens.py``.

Each golden runs a hand-ported rule of the Python app over a corpus (the texts of its tests, the site's own
wordings, and a fixed set of generated variants) and writes what it computes, so the Rust port must compute the
same: dates and periods, ticket prices, store event types, venue cities and event levels, web links, case folding,
and the settings file (what each saved format since 0.12 loads as, and the exact text the current one is written
as).
"""

import json
import math
import random
import struct
from collections.abc import Callable
from pathlib import Path
from typing import Any

from bounty_board.domain import events, pricing, store_event_kinds, web_links
from bounty_board.domain.dates import MONTHS, parse_date_range, parse_period
from bounty_board.domain.preferences import Settings, from_dict, to_dict

ROOT = Path(__file__).resolve().parent.parent.parent
SETTINGS_FIXTURES = ROOT / "tests" / "adapters" / "golden"
SEED = 20261215
"""The generated variants are the same on every run: the goldens only change when the Python rules do."""


def _variants(pieces: list[str], count: int, length: int, seed: int) -> list[str]:
    rng = random.Random(seed)
    return [" ".join(rng.choice(pieces) for _ in range(rng.randint(1, length))) for _ in range(count)]


DATE_TEXTS = [
    "November 28-29, 2026",
    "August 15-16 2026",
    "September 12, 2026",
    "Sept 5–6, 2026",
    "November 30 - December 1, 2026",
    "December 30 - January 2, 2027",
    "28-29 November 2026",
    "30 November - 1 December 2026",
    "Date: August 1st, 2026",
    "December 2026 onwards",
    "Sep – Oct, 2026",
    "",
    "TBA",
    "February 30, 2026",
    "Smarch 3, 2026",
    "November 29-28, 2026",
    "January 15-17, 2027\u200b",
    "October 1 – December 31, 2026",
    "Starting August 13, 2026",
    "January 2027",
    "August - September 2026",
    "August-September 2026",
    "March 2026 – March 2027",
    "December - January 2027",
    "February 2028",
    "August 2026 onwards",
    "October 2026 –",
    "2026 September – October",
    "2027: January",
    "March 2026 – May",
    "Sep 0000",
    "Sep - Oct, 0000",
    "December - January 0001",
    "Sep 0000 onwards",
    "Event Season 2026",
    "Every weekend",
    "November ２８, ２０２６",
    "Sat. 3rd Oct. 2026",
    "3rd - 4th Oct 2026",
    "May 2nd ~ May 3rd, 2026",
    "Feb 29, 2027",
    "February 29, 2028",
]
DATE_PIECES = [
    *sorted(MONTHS),
    "Sep.",
    "1",
    "2nd",
    "13",
    "31",
    "30th",
    "-",
    "–",
    "~",
    ",",
    "2025",
    "2026,",
    "0000",
    "9999",
    "onwards",
    "Starting",
    "\u200b",
    "TBA",
]


def dates_golden() -> list[dict[str, Any]]:
    """Every corpus text with the date range and the period it reads as (ISO dates, or null)."""

    def iso(value: Any) -> Any:
        return None if value is None else value.isoformat()

    out = []
    for text in DATE_TEXTS + _variants(DATE_PIECES, 600, 7, SEED):
        found, period = parse_date_range(text), parse_period(text)
        out.append({
            "text": text,
            "range": None if found is None else [iso(found.start), iso(found.end)],
            "period": None if period is None else [iso(period.start), iso(period.end)],
        })
    return out


PRICE_TEXTS = [
    ("Tournament details Date November 7, 2026 Price $37.00 Refund policy", ""),
    ("Event Cost The cost for this event is $41.00 USD Refunds are available", ""),
    ("ONE PIECE | Championship Offline Regionals Season 2 Normaler Preis €38,00 EUR", ""),
    ("Regional Player Ticket €38.00 Sold out Total €0.00", ""),
    ("Card shop gift 2€ with every order. Regional Player Ticket €38.00 Regional Day 2 €38.00", ""),
    ("Entry Fee: $55 CAD, Entry Fee: $30 CAD", ""),
    ("Entrada 299 kr per spelare", ""),
    ("Inscrição: 120,00", "BRL"),
    ("Regional entry 1.234,56 EUR and 1,234.56 USD", ""),
    ("Day 2 €38", ""),
    ("Price: 25.000 CLP", ""),
]
PRICE_PIECES = [
    "Regional",
    "entry",
    "Price:",
    "Preis",
    "Side Event",
    "Spectator",
    "Total",
    "+",
    "fee",
    "booking",
    "€38",
    "38€",
    "$37.00",
    "£0.00",
    "CA$41",
    "A$65",
    "US$20",
    "R$75",
    "1.234,56",
    "1,234.56",
    "25.000",
    "299 kr",
    "EUR",
    "USD",
    "sek",
    "Day 2",
    "Inscrição:",
    "12",
    "5,5",
]


def pricing_golden() -> dict[str, Any]:
    """The price each corpus text gives with each page currency, money labels, and page currencies."""
    texts = [text for text, _ in PRICE_TEXTS] + _variants(PRICE_PIECES, 500, 9, SEED + 1)
    prices = []
    for text in texts:
        for hint in ("", "USD", "AUD", "BRL", "NOK"):
            money = pricing.find_ticket_price(text, hint)
            prices.append({
                "text": text,
                "hint": hint,
                "money": None if money is None else [money.amount_minor, money.currency],
            })
    amounts = [0, 5, 50, 3800, 3850, 100000, 2500000, 123456789]
    currencies = ["EUR", "GBP", "USD", "CAD", "AUD", "NZD", "MXN", "BRL", "$", "CLP", "SEK", "CHF"]
    labels = [{"money": [a, c], "label": pricing.Money(a, c).label()} for a in amounts for c in currencies]
    pages = ['"currency":"BRL"', '"priceCurrency" : "EUR"', '"currencyCode":"usd"', '"currency":"XYZ"', "none"]
    return {"prices": prices, "labels": labels, "page_currency": {html: pricing.page_currency(html) for html in pages}}


SERIES = [
    "Pirates Party 2026 Vol.3",
    "ONE PIECE CARD GAME Standard Battle [October 2026]",
    "Store Championship 2026-2027",
    "Pre release OP-14",
    "Girls Cup 2026 Vol.1",
    "Sunday League (Season 2) Oct-Dec [EU] - OP",
    "[Official Shop] 2026",
    "Heroines Battle for Stores",
    "Launch Event: Two Legends",
    "Treasure Cup September-October 2026",
    "Weekly · Tournament | Vol 12.",
    "",
]
SERIES_PIECES = [
    "Cup",
    "League",
    "2026",
    "Vol.4",
    "October",
    "Sep-Nov",
    "[EU]",
    "(Season 1)",
    "OP",
    "-",
    ":",
    "|",
    "for stores",
    "Release",
    "Event",
    "One Piece Card Game",
    "Night",
    "Release Event",
    "pirates party",
]


def kinds_golden() -> dict[str, Any]:
    """Each series title's type, the alert settings' type, and upgrades of saved alert types."""
    titles = SERIES + _variants(SERIES_PIECES, 400, 6, SEED + 2)
    kinds = {title: store_event_kinds.store_event_kind(title) for title in titles}
    choices = [
        [],
        ["Other"],
        ["Treasure Cup", "Other"],
        ["Old Kind", "Pre-release"],
        list(store_event_kinds.ALL_STORE_EVENT_KINDS),
    ]
    knowns = [list(store_event_kinds.KINDS_KNOWN_UNTIL_0_18), list(store_event_kinds.ALL_STORE_EVENT_KINDS), []]
    upgrades = [
        {"alert_kinds": c, "known": k, "upgraded": store_event_kinds.upgrade_alert_kinds(c, k)}
        for c in choices
        for k in knowns
    ]
    return {
        "kinds": kinds,
        "alert_kinds": {k: store_event_kinds.alert_kind(k) for k in kinds.values()},
        "upgrades": upgrades,
    }


VENUES = [
    "Lee Valley Athletics Centre, Meridian Way, London, UK",
    "Indiana Convention Center, 200 South Capitol Avenue, Suite 300, Indianapolis, IN 46225, USA.",
    "PVA EXPO PRAHA, Beranových 667, 199 00 Praha 9, Czechia",
    "Westin, Krsnjavoga, Zagreb, Croatia",
    "Somewhere",
    "",
    "  Rua ², Porto , PT ",
    "Hall 3, Messe Essen, 45131 Essen, Germany",
]
TITLES = [
    "Championship 26-27 Regionals Season 2",
    "Treasure Cup December 2026",
    "Large Scale Extra Grand Battle 2026",
    "CS26-27 Store Championship October (Season 2)",
    "Pirates League: ONE PIECE CARD GAME Official Shop Edition 2026",
    "BANDAI CARD GAMES Fest 26-27 in LONDON",
    "Spiel Essen 2026",
    "Something new",
    "TREASURE CUP",
    "Straße Regional",
]
KINDS = ["Tournament", "Regularly Held, Beginner", "Convention Event, Demo", "OFFICIAL EVENTS, Tournament", ""]


def events_golden() -> dict[str, Any]:
    """Venue cities, tournament types, event levels and the comparison form."""
    return {
        "city_of": {venue: events.city_of(venue) for venue in VENUES},
        "tournament_type": {title: events.tournament_type(title) for title in TITLES},
        "event_level": [
            {"title": t, "kind": k, "level": events.event_level(events.EventPage("u", t, k, ""))}
            for t in TITLES
            for k in KINDS
        ],
        "normalize": {
            text: events.normalize(text) for text in ["  PPG  Event\tManagement ", "Straße\u00a0Ⅻ", "\x1cA\u3000B"]
        },
    }


URLS = [
    "http://a.test/x",
    "https://a.test",
    "HTTPS://A.TEST/?q=1#f",
    "http://[::1]:80/",
    "",
    "-flag",
    "file:///c:/x",
    "ms-msdt:/id",
    "https://",
    "/relative",
    " https://a.test",
    "https://a.test ",
    "https://a.test/\x00",
    "http://[::1",
    "https://[bad/x",
    "http://[::1]x:80/",
    "http://user@[fe80::1%25eth0]:8080/",
    "http://[v1.fe]/",
    "http://[1.2.3.4]/",
    "http://a\u2100b.test/",
    "http://caf\u00e9.test/",
    "ht\ttps://a.test/",
    "\x01https://a.test",
    "javascript:alert(1)",
    "https:a.test",
    "http://a.test\u3000",
]
URL_PIECES = [
    "http",
    "https",
    "HTTP",
    ":",
    "//",
    "/",
    "a.test",
    "[",
    "]",
    "::1",
    "@",
    "?",
    "#",
    " ",
    "\t",
    "%",
    "v1.x",
    "-",
]


def web_links_golden() -> dict[str, bool]:
    """Whether each address may be handed to a browser."""
    rng = random.Random(SEED + 3)
    generated = ["".join(rng.choice(URL_PIECES) for _ in range(rng.randint(1, 8))) for _ in range(400)]
    return {url: web_links.is_web_link(url) for url in URLS + generated}


def casefold_golden() -> dict[str, str]:
    """``str.casefold`` of texts in every script the app meets, and of every character whose folding is special."""
    special = "".join(
        chr(c) for c in range(0x110000) if not 0xD800 <= c <= 0xDFFF and chr(c).casefold() != chr(c).lower()
    )
    texts = ["Straße", "ΣΑΣ σας", "İstanbul", "ﬁﬂ", "ǅ", "Ꭰꭰ", "ÉCOLE", "東京", special]
    return {text: text.casefold() for text in texts}


def _fixed() -> Settings:
    """The settings of ``tests/adapters/test_settings_golden.py``: hand-picked values in every part of the file."""
    s = Settings(regions=["Europe", "Asia"], remind_days_before=7, language="es", close_to_tray=True)
    s.view.tab = "map"
    s.view.regionals.expanded = [3]
    s.view.regionals.prizes_open = [3, 4]
    s.view.stores.open_details = [41, 42]
    s.view.stores.history_open = [41]
    s.view.products.picked_picture = "https://example.test/products/op18-2.webp"
    s.view.map.center_latitude, s.view.map.center_longitude, s.view.map.zoom = 41.15, -8.61, 9.5
    s.view.map.selected = 3
    s.view.map.shared_events, s.view.map.shared_stores = [3, 5], [41]
    s.view.alerts.open = [7]
    s.updates.check, s.updates.skipped = False, "0.17.0"
    return s


EXTRA_FILES = {
    "unknown_and_missing": {"regions": ["*"], "email": {"enabled": True}, "obsolete": 1},
    "alert_kinds_without_known": {"stores": {"alert_kinds": ["Other", "Treasure Cup"]}},
    "alert_kinds_known_not_a_list": {"stores": {"alert_kinds": ["Pre-release"], "known_kinds": "all"}},
    "unicode_home": {"home": {"label": "A Coruña — 東京", "latitude": 43.36, "longitude": -8.41}},
    "window_moved": {
        "view": {"window": {"width": 1400.5, "height": 900, "left": -10.0, "top": 0.25, "maximized": True}}
    },
    "window_set_whole": {"view": {"window": {"width": 1400.0, "height": 820, "maximized": False}}},
}

WRONG_TYPES: dict[str, tuple[dict[str, Any], list[str]]] = {
    "theme_a_number": ({"theme": 5, "language": "es"}, ["/theme"]),
    "days_a_word": ({"remind_days_before": "x", "regions": ["Asia"]}, ["/remind_days_before"]),
    "days_not_whole": ({"remind_days_before": 7.5, "close_to_tray": True}, ["/remind_days_before"]),
    "kinds_not_names": ({"stores": {"alert_kinds": [1], "radius_km": 25}}, ["/stores/alert_kinds"]),
    "kinds_not_a_list": ({"stores": {"alert_kinds": "Other", "radius_km": 25}}, ["/stores/alert_kinds"]),
    "width_a_word": ({"view": {"tab": "map", "window": {"width": "wide", "maximized": True}}}, ["/view/window/width"]),
    "port_null": ({"email": {"smtp_port": None, "enabled": True}}, ["/email/smtp_port"]),
    "two_bad": ({"theme": [], "debug_log": "yes", "language": "fr"}, ["/theme", "/debug_log"]),
}
"""Files with values of the wrong type, and where: the Python app kept those values and every other one; the Rust
port keeps every other one and takes the default at those places (a Rust field can't hold the value)."""

UNREADABLE = {
    "email_not_an_object": {"email": "nope"},
    "stores_a_number": {"stores": 3},
    "view_window_a_list": {"view": {"window": [1, 2]}},
    "not_an_object": ["not", "an", "object"],
}
"""Files the Python app can't read (a part that should be an object isn't): moved aside, defaults used."""


def _unreadable(data: Any) -> bool:
    try:
        from_dict(data)
    except (TypeError, AttributeError):
        return True
    return False


def _float_reprs() -> list[list[Any]]:
    """Floats as Python's ``repr`` (and so ``json.dumps``) writes them, each given by its IEEE 754 bits (JSON
    readers may round a decimal float differently)."""
    rng = random.Random(SEED + 4)
    picked = [
        0.0,
        -0.0,
        41.15,
        -8.61,
        9.5,
        1e16,
        1e15,
        1e-4,
        1e-5,
        1.5e-7,
        123456789012345680.0,
        5e-324,
        1.7976931348623157e308,
    ]
    picked += [rng.uniform(-200, 200) for _ in range(200)]
    while len(picked) < 600:
        value = struct.unpack("<d", rng.getrandbits(64).to_bytes(8, "little"))[0]
        if math.isfinite(value):
            picked.append(value)
    return [[int.from_bytes(struct.pack("<d", value), "little"), repr(value)] for value in picked]


def settings_golden() -> dict[str, Any]:
    """The text the fixed settings are written as, the defaults, and what every saved file loads as."""
    files = {
        path.stem.removeprefix("settings_"): path.read_text(encoding="utf-8")
        for path in sorted(SETTINGS_FIXTURES.glob("settings_*.json"))
    }
    files.update({name: json.dumps(data) for name, data in EXTRA_FILES.items()})
    return {
        "written": json.dumps(to_dict(_fixed()), indent=2),
        "defaults": to_dict(Settings()),
        "floats": _float_reprs(),
        "files": {
            name: {
                "text": text,
                "loaded": to_dict(from_dict(json.loads(text))),
                "written": json.dumps(to_dict(from_dict(json.loads(text))), indent=2),
            }
            for name, text in files.items()
        },
        "wrong_types": {
            name: {"text": json.dumps(data), "loaded": to_dict(from_dict(data)), "bad": bad}
            for name, (data, bad) in WRONG_TYPES.items()
        },
        "unreadable": {
            name: {"text": json.dumps(data), "unreadable": _unreadable(data)} for name, data in UNREADABLE.items()
        },
    }


GOLDENS: dict[Path, Callable[[], Any]] = {
    Path("crates/model/core/goldens/dates.json"): dates_golden,
    Path("crates/model/core/goldens/pricing.json"): pricing_golden,
    Path("crates/model/core/goldens/store_event_kinds.json"): kinds_golden,
    Path("crates/model/core/goldens/events.json"): events_golden,
    Path("crates/model/core/goldens/web_links.json"): web_links_golden,
    Path("crates/model/core/goldens/casefold.json"): casefold_golden,
    Path("crates/model/settings/goldens/settings.json"): settings_golden,
}
