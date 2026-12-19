#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/15 14:38:16.155818
Revised: 2026/12/15 15:55:56.289187

The differential goldens of batch A1 (``model/licence``), read by ``scripts/rust_goldens.py``.

Each golden runs a rule of the Python licence over a corpus (the texts of its tests, Clavren's test vectors, and
a fixed set of generated variants) and writes what it computes, so the Rust port must compute the same: how a
typed key reads, how base64url text decodes (Python's is lenient), what claims a token carries, the saved licence
state (the checked-in file byte for byte, and what a set of saved texts loads as), and the two Python readers the
state and the tokens go through: ``json.loads`` (with ``json.dumps`` writing back) and ``datetime.fromisoformat``.
"""

import base64
import datetime as dt
import json
import random
from collections.abc import Callable
from pathlib import Path
from typing import Any

from bounty_board.domain.licence import (
    CROCKFORD,
    LicenceState,
    b64decode,
    b64encode,
    check_message,
    normalize_key,
    unverified_claims,
)

ROOT = Path(__file__).resolve().parent.parent.parent
STATE_FIXTURE = ROOT / "tests" / "domain" / "golden" / "licence_state.json"
SEED = 20261215
"""The generated variants are the same on every run: the goldens only change when the Python rules do."""

KEY_TEXTS = [
    "BRN-79YN-44XQ-W025-377Z",
    "brn 79yn 44xq w025 377z",
    "BRN79YN44XQWO25377Z",
    " brn-79yn44xq-wO25-377z ",
    "BRN-79YN-44XQ-W025-3I7Z",
    "BRN-79YN-44XQ-W025-3l7Z",
    "",
    "BRN",
    "BRN-79YN-44XQ-W025-377",
    "BRN-79YN-44XQ-W025-377ZZ",
    "XYZ-79YN-44XQ-W025-377Z",
    "79YN-44XQ-W025-377Z-BRNA",
    "BRN-79YN-44XQ-W025-377U",
    "BRN-79YN-44XQ-W025-377!",
    "BRN-79YN-44XQ-W025-377Ẑ",
    "BRN-79YN-44XQ-W025-377ı",
    "BRN-79YN-44XQ-W025-37ß",
    "BRN-79YN-44XQ-W025-377Ｂ",
    "BRN\t79YN\t44XQ\tW025\t377Z",
    "BRN_79YN_44XQ_W025_377Z",
    "BRN-2222-3333-4444-5555",
    "brn-oooo-iiii-llll-0000",
]
"""The tests' keys, then letters whose upper case is another letter (dotless i, sharp s, full width)."""


def _key_variants(count: int) -> list[str]:
    rng = random.Random(SEED)
    pieces = [*CROCKFORD, *"abcdefghijklmnopqrstuvwxyz", *"ILOU", " ", "-", "\t", "ı", "ß", "!"]
    out = []
    for _ in range(count):
        body = "".join(rng.choice(pieces) for _ in range(rng.randint(12, 22)))
        out.append(rng.choice(["BRN", "brn", "BRN-", "Brn ", ""]) + body)
    return out


B64_TEXTS = [
    "-_8",
    "-_8=",
    "A",
    "*-*-",
    "",
    "AA",
    "AAA",
    "AAAA",
    "AAAA****",
    "AAAA**",
    "+/+/",
    "ab cd",
    "a\nbcd",
    "ñAAA",
    "AAAAA",
    "AB",
    "AQ",
    "AR",
    "AAB",
    "QUJD",
    "QUJDRA",
    "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8",
    "c2VlZC1mb3ItYS1nb2xkZW4tZmlsZS1vbmx5LTMyYg",
]
"""The tests' texts, then Python's leniency: characters outside the alphabet skipped, ``+``/``/`` read, the bits
after the last byte dropped."""


def _b64_variants(count: int) -> list[str]:
    rng = random.Random(SEED + 1)
    pieces = [*"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_", "+", "/", "*", " ", "."]
    return ["".join(rng.choice(pieces) for _ in range(rng.randint(0, 14))) for _ in range(count)]


def _hex(data: bytes | None) -> str | None:
    return None if data is None else data.hex()


def keys_golden() -> dict[str, Any]:
    """How each typed key reads (``None``: refused), and how each text decodes as base64url (hex, or ``None``)."""
    return {
        "keys": [[text, normalize_key(text)] for text in KEY_TEXTS + _key_variants(300)],
        "base64": [[text, _hex(b64decode(text))] for text in B64_TEXTS + _b64_variants(300)],
        "encode": [[data.hex(), b64encode(data)] for data in (bytes(range(n)) for n in range(0, 40, 3))],
        "check_message": check_message(
            "01900000-0000-7000-8000-000000000001", "01900000-0000-7000-8000-000000000002", bytes(range(32))
        ),
    }


def _part(value: Any) -> str:
    return b64encode(json.dumps(value).encode())


CLAIMS = {"aud": "bounty-board", "act": "a", "dev": "d", "iat": 10, "exp": 20}
PAYLOADS: list[Any] = [
    CLAIMS,
    {**CLAIMS, "lic_exp": 15, "test": True},
    {**CLAIMS, "test": "yes"},
    {**CLAIMS, "test": 1},
    {**CLAIMS, "lic_exp": None},
    {**CLAIMS, "lic_exp": "15"},
    {**CLAIMS, "lic_exp": 1.5},
    {**CLAIMS, "iat": "10"},
    {**CLAIMS, "iat": 10.0},
    {**CLAIMS, "exp": True},
    {**CLAIMS, "exp": -5},
    {**CLAIMS, "aud": None},
    {**CLAIMS, "aud": 5},
    {**CLAIMS, "act": True},
    {**CLAIMS, "dev": False},
    {**CLAIMS, "extra": [1, 2]},
    {**CLAIMS, "exp": 2**64},
    {**CLAIMS, "exp": 10**30, "iat": -(2**70)},
    {**CLAIMS, "lic_exp": 2**63, "iat": -(2**63) - 1},
    {**CLAIMS, "aud": 1.5, "act": 1e300, "dev": [1, {"a": None}]},
    {**CLAIMS, "aud": ["\u00e9", "it's", 'say "hi"', "both '\"", "\u00a0\u00ad\x7f\x00\n\t\\"], "act": [-0.0, 1e-7]},
    {**CLAIMS, "aud": {"k": [True, False, 2**70]}, "act": "\ud800", "dev": ["\udc00"]},
    {k: v for k, v in CLAIMS.items() if k != "act"},
    {k: v for k, v in CLAIMS.items() if k != "exp"},
    [1],
    "text",
    None,
]


def _whole(number: int | None) -> int | str | None:
    """A whole number of the claims; one past 64 bits as its digits (a JSON reader may not hold it)."""
    if number is None or -(2**63) <= number < 2**63:
        return number
    return str(number)


def _text(text: str) -> str:
    """A claim's text as Rust holds it: a lone surrogate (Rust text can't hold one) as U+FFFD, the named exception."""
    return text.encode("utf-16-le", "surrogatepass").decode("utf-16-le", "replace")


def claims_golden() -> list[list[Any]]:
    """What claims each token carries, unverified (``None``: not a token); a whole number past 64 bits as text."""
    tokens = [f"{_part({})}.{_part(payload)}.sig" for payload in PAYLOADS]
    tokens += [
        "not a token",
        "a.b",
        "a.!!!.c",
        f"a.{b64encode(b'not json')}.c",
        f"a.{_part(CLAIMS)}.c.d",
        f".{_part(CLAIMS)}.",
        f"a.{base64.urlsafe_b64encode(json.dumps(CLAIMS).encode()).decode()}.c",
        f"a.{b64encode(b'{"aud": NaN, "act": Infinity, "dev": -Infinity, "iat": 1, "exp": 2}')}.c",
        f"a.{b64encode(b'{"aud": "a", "act": "b", "dev": "c", "iat": 1, "exp": 2, "exp": 3}')}.c",
        f"a.{b64encode(b'{"aud": "a", "act": "b", "dev": "c", "iat": 1, "exp": 1' + b'0' * 4300 + b'}')}.c",
        f"a.{b64encode(b'{"aud": "a", "act": "b", "dev": "c", "iat": 1, "exp": 1' + b'0' * 4299 + b'}')}.c",
        f"a.{b64encode(json.dumps(CLAIMS).encode('utf-16'))}.c",
        f"a.{b64encode(b'\xef\xbb\xbf' + json.dumps(CLAIMS).encode())}.c",
    ]
    out = []
    for token in tokens:
        claims = unverified_claims(token)
        shown = (
            None
            if claims is None
            else {
                "aud": _text(claims.aud),
                "act": _text(claims.act),
                "dev": _text(claims.dev),
                "iat": _whole(claims.iat),
                "exp": _whole(claims.exp),
                "lic_exp": _whole(claims.lic_exp),
                "test": claims.test,
            }
        )
        out.append([token, shown])
    return out


SAVED_TEXTS = [
    b'{"activation": "a"}',
    b"{}",
    b'{"device_key": null, "rewound_seconds": 7, "unknown": [1]}',
    b'{"latest_seen": "2026-11-14T12:00:00+00:00", "last_seen": "2026-11-14T12:00:00.250000+00:00"}',
    b'{"last_check": "2026-11-14T12:00:00Z", "refusal": "revoked"}',
    b'{"token": "t\\u00f1\\n\\"q\\"", "activation": "\\ud83d\\ude00"}',
    b'{"clock_offset_seconds": -42, "rewound_seconds": 0}',
    b"",
    b"[]",
    b"null",
    b'{"refusal": "gone"}',
    b'{"latest_seen": "yesterday"}',
    b'{"rewound_seconds": "3"}',
    b'{"rewound_seconds": true}',
    b'{"rewound_seconds": null}',
    b'{"clock_offset_seconds": 1.5}',
    b'{"last_check": 5}',
    b'{"activation": 5}',
    b'{"device_key": true, "token": false}',
    b'{"token": [1, "\\u00e9", {"b": 1, "a": 2.50, "b": null}], "activation": {}}',
    b'{"activation": 1e400, "device_key": -0.0, "token": 1E5}',
    b'{"activation": NaN, "token": -Infinity}',
    b'{"activation": 12345678901234567890123}',
    b'{"activation": "\\ud800", "token": "\\udc00x\\ud83d"}',
    b'{"latest_seen": "2026-11-14T12:00:00"}',
    b'{"latest_seen": "2026-11-14T12:00:00+02:00", "last_seen": "2026-11-14T12:00:00.5-05:30"}',
    b'{"latest_seen": "2026-11-14 12:00:00", "last_check": "2026-11-14", "refusal_at": "20261114T120000"}',
    b'{"latest_seen": "2026-11-14T12:00:00.123456789+00:00", "last_seen": "2026-11-14T12:00:00+02:00:30"}',
    b'{"latest_seen": "2026-W46-6", "last_seen": "2026-11-14T12"}',
    b'{"latest_seen": "2026-11-14T12:00:00z"}',
    b'{"latest_seen": "9999-12-31T23:59:59-23:59", "last_seen": "0001-01-01T00:00:00+23:59"}',
    b'{"rewound_seconds": 100000000000000000000000, "clock_offset_seconds": -100000000000000000000000}',
    b'{"rewound_seconds": 9223372036854775807, "clock_offset_seconds": -9223372036854775808}',
    b'{"rewound_seconds": 9223372036854775808}',
    b'{"rewound_seconds": -0}',
    b'{"rewound_seconds": 1e3}',
    b'{"rewound_seconds": NaN}',
    b'{"activation": "a", "activation": "b"}',
    b'\xef\xbb\xbf{"activation": "a"}',
    '{"activation": "\u00e9"}'.encode("utf-16"),
    '{"activation": "a"}'.encode("utf-16-le"),
    '{"activation": "a"}'.encode("utf-32"),
    b'{"activation": "\xed\xa0\x80"}',
    b'{"activation": "\xff"}',
    b' {"activation": "a"} ',
    b'{"activation": "a"} x',
]
"""Saved texts every app version may meet: fewer fields, unknown ones, other offsets, escapes, and damage."""


def state_golden() -> dict[str, Any]:
    """The checked-in licence file byte for byte, and what each saved text loads as (written back as the app
    writes it; ``None`` when it is refused)."""
    loaded = []
    for raw in SAVED_TEXTS:
        try:
            written: str | None = LicenceState.from_json(raw).to_json().decode()
        except ValueError:
            written = None
        loaded.append([raw.hex(), written])
    return {"saved": STATE_FIXTURE.read_text(encoding="utf-8"), "loaded": loaded}


JSON_TEXTS = [
    b"",
    b" ",
    b"null",
    b"true",
    b"false",
    b"nul",
    b"NaN",
    b"Infinity",
    b"-Infinity",
    b"-Inf",
    b"0",
    b"-0",
    b"-",
    b"01",
    b"1.",
    b"1.5",
    b".5",
    b"1e5",
    b"1E+5",
    b"1e-5",
    b"1e",
    b"1e+",
    b"-0.0",
    b"1e400",
    b"-1e400",
    b"1.7976931348623157e308",
    b"5e-324",
    b"0.1",
    b"0.0001",
    b"0.00001",
    b"123456789012345678",
    b"1234567890123456.0",
    b"12345678901234567.0",
    b"1e16",
    b"1e15",
    b"9" * 4300,
    b"9" * 4301,
    b"-" + b"9" * 4300,
    b'""',
    b'"a\\"b"',
    b'"\\"\\\\\\/\\b\\f\\n\\r\\t"',
    b'"\\u00e9\\u00E9"',
    b'"\\ud83d\\ude00"',
    b'"\\ud83d"',
    b'"\\ude00\\ud83d"',
    b'"\\u12"',
    b'"\\u12g4"',
    b'"\\x"',
    b'"\\',
    b'"a',
    b'"\x01"',
    b'"\x7f\xc3\xa9\xf0\x9f\x98\x80"',
    b'"\xed\xa0\x80"',
    b'"\xed\xa0"',
    b'"\xc3"',
    b"[]",
    b"[ ]",
    b"[1,]",
    b"[,1]",
    b"[1 2]",
    b"[1,[2,[3]]]",
    b"[",
    b"{}",
    b"{ }",
    b'{"a":1,}',
    b'{"a" 1}',
    b"{1:1}",
    b'{"a":1 "b":2}',
    b'{"b":1,"a":2,"b":3}',
    b'{"a":{"b":[true,false,null]}}',
    b"\t\n\r [1] \r\n",
    b"\x0c[1]",
    b"[1] [2]",
    b"[" * 499 + b"]" * 499,
    b"\xef\xbb\xbf[1]",
    b"\xef\xbb\xbf\xef\xbb\xbf[1]",
    "[1]".encode("utf-16"),
    "[1]".encode("utf-16-be"),
    "[1]".encode("utf-16-le"),
    "[1]".encode("utf-32"),
    "[1]".encode("utf-32-be"),
    "[1]".encode("utf-32-le"),
    '"\U0001f600"'.encode("utf-32-le"),
    "1".encode("utf-16-be"),
    "1".encode("utf-16-le"),
    b"\x00\x00\x00",
    b"\xff\xfe\x00\x00\x00\x00\x11\x00",
    b"\xfe\xff\x00",
    b"\xff\xfe\x00\xd8",
]
"""JSON texts as Python's ``json.loads`` reads them: its extensions (``NaN``, ``Infinity``), whole numbers of any
size (up to 4300 digits), lone surrogates, encodings found by their zero bytes, and what it refuses."""


def json_golden() -> list[list[Any]]:
    """What each JSON text loads as, written back compact (``None``: refused)."""
    out = []
    for raw in JSON_TEXTS:
        try:
            written: str | None = json.dumps(json.loads(raw), separators=(",", ":"))
        except (ValueError, RecursionError):
            written = None
        out.append([raw.hex(), written])
    return out


TIME_TEXTS = [
    "2026-11-14T12:00:00+00:00",
    "2026-11-14T12:00:00",
    "2026-11-14T12:00:00Z",
    "2026-11-14T12:00:00z",
    "2026-11-14T12:00:00ZZ",
    "2026-11-14T12:00:00+02:00",
    "2026-11-14T12:00:00-05:30",
    "2026-11-14T12:00:00+0200",
    "2026-11-14T12:00:00+02",
    "2026-11-14T12:00:00+2",
    "2026-11-14T12:00:00+020",
    "2026-11-14T12:00:00+02:00:30",
    "2026-11-14T12:00:00+02:00:30.5",
    "2026-11-14T12:00:00+020030.000001",
    "2026-11-14T12:00:00+23:59:59.999999",
    "2026-11-14T12:00:00+24:00",
    "2026-11-14T12:00:00-00:00",
    "2026-11-14T12:00:00+00:99",
    "2026-11-14T12:00:00+02:0",
    "2026-11-14T12:00:00+02:00x",
    "2026-11-14T12:00:00.5",
    "2026-11-14T12:00:00,5",
    "2026-11-14T12:00:00.123456789",
    "2026-11-14T12:00:00.",
    "2026-11-14T12:00:00.x",
    "2026-11-14T12:00:00:00",
    "2026-11-14T12:00:00:5",
    "2026-11-14T12:00",
    "2026-11-14T12",
    "2026-11-14T1",
    "2026-11-14T",
    "2026-11-14T120000",
    "2026-11-14T1200",
    "2026-11-14T12:0000",
    "2026-11-14T1200:00",
    "2026-11-14T24:00:00",
    "2026-11-14T23:60:00",
    "2026-11-14T23:59:60",
    "2026-11-14 12:00:00",
    "2026-11-14x12:00:00",
    "2026-11-14\u00e912:00:00",
    "2026-11-14\u20ac12:00:00",
    "2026-11-14\U0001f60012:00:00",
    "2026-11-14\ud80012:00:00",
    "2026-11-14T12:00:00\ud800",
    "2026-11-14",
    "2026-11-1",
    "20261114",
    "20261114T120000",
    "20261114T12:00:00",
    "2026-1114",
    "202611-14",
    "2026-02-29",
    "2024-02-29",
    "2026-13-01",
    "2026-00-01",
    "0000-01-01",
    "0001-01-01T00:00:00",
    "9999-12-31T23:59:59.999999",
    "9999-12-31T23:59:59-23:59",
    "0001-01-01T00:00:00+23:59",
    "2026-W46",
    "2026-W46-6",
    "2026-W46-8",
    "2026-W46-0",
    "2026-W46-",
    "2026-W46T12:00",
    "2026-W46-6T12:00",
    "2026-W46-612:00",
    "2026-W53-1",
    "2020-W53-1",
    "2026-W00-1",
    "2026W46",
    "2026W466",
    "2026W466T12",
    "2026W46612",
    "2026W461200",
    "2026W4",
    "2026W46-6",
    "9999-W52-6",
    "0001-W01-1",
    "abcdefg",
    "2026-11-14T12:00:00\x00",
    "2026-11-14\x0012:00",
    "",
    "202611",
    "2026-1",
]
"""Times the saved state may hold, as ``datetime.fromisoformat`` (its C code) reads them."""


def _time_variants(count: int) -> list[str]:
    rng = random.Random(SEED + 2)
    pieces = ["2026", "-", "11", "14", "T", " ", "12", ":", "00", "30", ".", ",", "5", "Z", "+", "-", "W", "46", "6"]
    return ["".join(rng.choice(pieces) for _ in range(rng.randint(3, 12))) for _ in range(count)]


def _units(text: str) -> list[int]:
    raw = text.encode("utf-16-le", "surrogatepass")
    return [int.from_bytes(raw[i : i + 2], "little") for i in range(0, len(raw), 2)]


def times_golden() -> list[list[Any]]:
    """Each time text (UTF-16 units) as ``isoformat`` writes it back and its moment in microseconds since the
    epoch (a time without an offset taken as UTC), or ``None`` when it is refused."""
    out = []
    for text in TIME_TEXTS + _time_variants(400):
        try:
            time = dt.datetime.fromisoformat(text)
        except ValueError:
            out.append([_units(text), None])
            continue
        utc = time if time.tzinfo is not None else time.replace(tzinfo=dt.UTC)
        epoch = dt.datetime(1970, 1, 1, tzinfo=dt.UTC)
        out.append([_units(text), [time.isoformat(), (utc - epoch) // dt.timedelta(microseconds=1)]])
    return out


GOLDENS: dict[Path, Callable[[], Any]] = {
    Path("crates/model/licence/goldens/keys.json"): keys_golden,
    Path("crates/model/licence/goldens/claims.json"): claims_golden,
    Path("crates/model/licence/goldens/licence_state.json"): state_golden,
    Path("crates/model/licence/goldens/python_json.json"): json_golden,
    Path("crates/model/licence/goldens/python_times.json"): times_golden,
}
