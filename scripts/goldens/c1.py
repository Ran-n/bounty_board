#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/16 04:20:53.290558
Revised: 2026/12/16 04:20:53.290558

The differential golden of batch C1 (``platform/database``), read by ``scripts/rust_goldens.py``.

It copies ``crates/platform/database/fixtures/python_0015.db`` (built by ``c1_fixture.py``) to a scratch folder, opens
it with the Python app, and writes what it holds: the schema (``sqlite_master``), every row of every table as SQLite
returns it, and what each repository reads from it. The Rust test hands the same file over (``schema_version`` = 1,
``alembic_version`` dropped) and must read every row and every repository answer the same. Instants are written as
microseconds since 1970 (UTC), as the other goldens do.
"""

import datetime as dt
import importlib.util
import shutil
import sqlite3
import tempfile
from dataclasses import asdict
from pathlib import Path
from typing import Any

from bounty_board.adapters.sqlite.db import make_engine, migrate
from bounty_board.adapters.sqlite.repositories.store_events import _zone_name
from bounty_board.adapters.sqlite.unit_of_work import SqlUnitOfWorkFactory
from bounty_board.domain.events import EventPage, FieldChange, Regional
from bounty_board.domain.products import Product
from bounty_board.domain.store_events import StoreEvent

_SPEC = importlib.util.spec_from_file_location("c1_fixture", Path(__file__).with_name("c1_fixture.py"))
assert _SPEC is not None and _SPEC.loader is not None
fixture = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(fixture)

EPOCH = dt.datetime(1970, 1, 1, tzinfo=dt.UTC)
PAGE_B = fixture.PAGE_B
at = fixture.at


def _micros(moment: dt.datetime | None) -> int | None:
    if moment is None:
        return None
    return (moment - EPOCH) // dt.timedelta(microseconds=1)


def _page(page: EventPage) -> dict[str, Any]:
    return {"url": page.url, "title": page.title, "kind": page.kind, "period": page.period}


def _regional(r: Regional) -> dict[str, Any]:
    return {
        "page_url": r.page_url,
        "region": r.region,
        "organizer": r.organizer,
        "date_text": r.date_text,
        "venue": r.venue,
        "link": r.link,
        "registration_note": r.registration_note,
    }


def _changes(history: list[tuple[dt.datetime, FieldChange]]) -> list[list[Any]]:
    return [[_micros(at), c.field, c.old, c.new] for at, c in history]


def _events_read(u: Any) -> dict[str, Any]:
    pages = u.events.stored_pages()
    regionals = u.events.regionals()
    return {
        "is_empty": u.events.is_empty(),
        "stored_pages": {url: {"page": _page(s.page), "removed": s.removed} for url, s in pages.items()},
        "pages": [
            {
                "page": _page(t.page),
                "first_seen": _micros(t.first_seen),
                "removed_at": _micros(t.removed_at),
                "last_changed_at": _micros(t.last_changed_at),
            }
            for t in u.events.pages()
        ],
        "page_changes": {url: _changes(u.events.page_changes(url)) for url in pages},
        "stored_regionals": {
            url: [
                {"id": s.id, "regional": _regional(s.regional), "removed": s.removed}
                for s in u.events.stored_regionals(url)
            ]
            for url in pages
        },
        "regionals": [
            {
                "id": t.id,
                "regional": _regional(t.regional),
                "first_seen": _micros(t.first_seen),
                "removed_at": _micros(t.removed_at),
                "last_changed_at": _micros(t.last_changed_at),
            }
            for t in regionals
        ],
        "changes": {str(t.id): _changes(u.events.changes(t.id)) for t in regionals},
        "last_change": {
            f"{t.id}/{field}": _micros(u.events.last_change(t.id, field))
            for t in regionals
            for field in ("date_text", "venue")
        },
    }


def _notifications_read(u: Any) -> dict[str, Any]:
    recent = u.notifications.recent(200)
    sent = {}
    for kind, owner in (("reminder", 1), ("reminder", 2), ("summary", 1)):
        for since_name, since in (("ever", None), ("t0", at()), ("t1", at(1))):
            sent[f"regional/{kind}/{owner}/{since_name}"] = u.notifications.sent_since(kind, owner, since)
    for since_name, since in (("ever", None), ("t1", at(1, 30)), ("later", at(1, 31))):
        sent[f"store_event/{since_name}"] = u.notifications.sent_for_store_event("store_reminder", 101, since)
        sent[f"page/{since_name}"] = u.notifications.sent_for_page("site_warning", PAGE_B, since)
        sent[f"product/{since_name}"] = u.notifications.sent_for_product("product_released", 1, since)
    return {
        "recent": [
            {
                "id": n.id,
                "created_at": _micros(n.created_at),
                "kind": n.kind,
                "title": n.title,
                "body": n.body,
                "link": n.link,
                "read": n.read,
                "deliveries": [[d.channel, d.ok, d.error] for d in n.deliveries],
            }
            for n in recent
        ],
        "recent_2": [n.id for n in u.notifications.recent(2)],
        "unread_count": u.notifications.unread_count(),
        "sent": sent,
    }


def _run(record: Any) -> dict[str, Any] | None:
    if record is None:
        return None
    outcome = record.outcome
    return {
        "id": record.id,
        "started_at": _micros(record.started_at),
        "finished_at": _micros(record.finished_at),
        "outcome": None
        if outcome is None
        else {
            "ok": outcome.ok,
            "pages_found": outcome.pages_found,
            "regionals_found": outcome.regionals_found,
            "alerts": outcome.alerts,
            "error": outcome.error,
            "store_events_found": outcome.store_events_found,
        },
    }


def _small_reads(u: Any) -> dict[str, Any]:
    counts = u.stats.counts()
    return {
        "runs": {"last": _run(u.runs.last()), "last_successful": _run(u.runs.last_successful())},
        "venues": {
            "known": {q: None if c is None else [c.latitude, c.longitude] for q, c in u.venues.known().items()},
            "countries": u.venues.countries(),
        },
        "prizes": {
            "all": {url: [[t.label, list(t.items)] for t in table] for url, table in u.prizes.all().items()},
            "pictures": {url: [[p.caption, list(p.urls)] for p in g] for url, g in u.prizes.pictures().items()},
        },
        "prices": {
            str(rid): {
                "money": None if p.money is None else [p.money.amount_minor, p.money.currency],
                "checked_at": _micros(p.checked_at),
            }
            for rid, p in u.prices.all().items()
        },
        "players": [asdict(p) for p in u.players.all()],
        "attendance": {str(rid): sorted(players) for rid, players in u.attendance.all().items()},
        "stats": {
            "tournaments": counts.tournaments,
            "store_events": counts.store_events,
            "products": counts.products,
            "players": counts.players,
            "unread_alerts": counts.unread_alerts,
        },
    }


def _entries_read(u: Any) -> dict[str, Any]:
    return {
        "armed": [[a.player_id, a.event_id, _micros(a.armed_at)] for a in u.auto_entries.armed()],
        "rules": [
            {
                "player_id": r.player_id,
                "scope": str(r.scope),
                "store_id": r.store_id,
                "weekdays": sorted(r.weekdays),
                "kinds": sorted(r.kinds),
                "id": r.id,
                "position": r.position,
            }
            for r in u.auto_entry_rules.all()
        ],
        "skipped": sorted([list(pair) for pair in u.auto_entry_rules.skipped()]),
    }


def _product(p: Product) -> dict[str, Any]:
    return {
        "link": p.link,
        "title": p.title,
        "category": p.category,
        "release_date": None if p.release_date is None else p.release_date.isoformat(),
        "price": p.price,
        "image": p.image,
        "tags": list(p.tags),
    }


def _products_read(u: Any) -> dict[str, Any]:
    stored = u.products.stored()
    return {
        "stored": [{"id": s.id, "product": _product(s.product)} for s in stored],
        "tracked": [
            {
                "id": t.id,
                "product": _product(t.product),
                "first_seen": _micros(t.first_seen),
                "last_changed_at": _micros(t.last_changed_at),
                "announced": t.announced,
            }
            for t in u.products.tracked()
        ],
        "last_read": _micros(u.products.last_read()),
        "changes": {str(s.id): _changes(u.products.changes(s.id)) for s in stored},
        "last_change": {
            f"{s.id}/{field}": _micros(u.products.last_change(s.id, field))
            for s in stored
            for field in ("release_date", "price")
        },
    }


def _store_event(e: StoreEvent) -> dict[str, Any]:
    offset = e.starts_at.utcoffset()
    return {
        "id": e.id,
        "store_id": e.store_id,
        "store_name": e.store_name,
        "series": e.series,
        "starts_at": {
            "utc": _micros(e.starts_at),
            "zone": _zone_name(e.starts_at),
            "offset_seconds": None if offset is None else int(offset.total_seconds()),
        },
        "address": e.address,
        "coordinates": None if e.coordinates is None else [e.coordinates.latitude, e.coordinates.longitude],
        "entry_fee": None if e.entry_fee is None else [e.entry_fee.amount_minor, e.entry_fee.currency],
        "capacity": e.capacity,
        "lottery": e.lottery,
        "registration_opens_at": _micros(e.registration_opens_at),
        "cancelled": e.cancelled,
        "store_link": e.store_link,
        "listed_at": _micros(e.listed_at),
    }


def _store_events_read(u: Any) -> dict[str, Any]:
    stored = u.store_events.stored()
    return {
        "stored": {str(i): {"event": _store_event(s.event), "removed": s.removed} for i, s in stored.items()},
        "tracked": [
            {
                "event": _store_event(t.event),
                "first_seen": _micros(t.first_seen),
                "removed_at": _micros(t.removed_at),
                "last_changed_at": _micros(t.last_changed_at),
            }
            for t in u.store_events.tracked()
        ],
        "last_sync": _micros(u.store_events.last_sync()),
        "changes": {str(i): _changes(u.store_events.changes(i)) for i in stored},
        "last_change": {
            f"{i}/{field}": _micros(u.store_events.last_change(i, field))
            for i in stored
            for field in ("entry_fee", "starts_at")
        },
        "store_names": {str(i): name for i, name in u.store_events.store_names().items()},
    }


def _tables(path: Path) -> dict[str, Any]:
    connection = sqlite3.connect(path)
    try:
        schema = [
            list(row)
            for row in connection.execute("SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY type, name")
        ]
        tables: dict[str, Any] = {}
        for (name,) in connection.execute("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name"):
            cursor = connection.execute(f'SELECT * FROM "{name}" ORDER BY rowid')
            tables[name] = {
                "columns": [d[0] for d in cursor.description],
                "rows": [list(row) for row in cursor.fetchall()],
            }
        return {"schema": schema, "tables": tables}
    finally:
        connection.close()


def fixture_golden() -> dict[str, Any]:
    """The fixture as SQLite holds it, and as the Python repositories read it."""
    if not fixture.FIXTURE.is_file():
        fixture.build_fixture(fixture.FIXTURE)
    with tempfile.TemporaryDirectory(prefix="bounty-board-c1-") as folder:
        copy = Path(folder) / fixture.FIXTURE.name
        shutil.copyfile(fixture.FIXTURE, copy)
        engine = make_engine(copy)
        try:
            migrate(engine)  # at the last revision: left alone
            with SqlUnitOfWorkFactory(engine)() as u:
                reads = {
                    "events": _events_read(u),
                    "notifications": _notifications_read(u),
                    "entries": _entries_read(u),
                    "products": _products_read(u),
                    "store_events": _store_events_read(u),
                    **_small_reads(u),
                }
        finally:
            engine.dispose()
        return {"revision": fixture.REVISION, **_tables(copy), "reads": reads}


GOLDENS = {fixture.CRATE / "goldens" / "python_0015.json": fixture_golden}
