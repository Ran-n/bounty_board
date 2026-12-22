#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/16 04:20:53.439882
Revised: 2026/12/22 23:57:26.991492

The database the hand-over test of batch C1 (``platform/database``) opens: a database the Python app made, its Alembic
migrations run to the last revision, then filled through its own repositories with demo data only (fictional players,
stores and events; never a copy of a real data folder). ``scripts/goldens/c1.py`` writes what Python reads from it.
Build it again only when the last Python migration changes, then run ``scripts/rust_goldens.py``:

    uv run python scripts/goldens/c1_fixture.py --build-fixture
"""

import argparse
import datetime as dt
import sqlite3
import sys
from dataclasses import replace
from pathlib import Path
from typing import Any
from zoneinfo import ZoneInfo

from bounty_board.adapters.sqlite.db import head_revisions, make_engine, migrate
from bounty_board.adapters.sqlite.unit_of_work import SqlUnitOfWorkFactory
from bounty_board.application.ports.store import Delivery, NewNotification, RunOutcome
from bounty_board.domain.auto_entry_rules import AutoEntryRule, RuleScope
from bounty_board.domain.diff import diff_pages, diff_regionals
from bounty_board.domain.events import EventPage, FieldChange, Regional
from bounty_board.domain.geo import Coordinates, Place
from bounty_board.domain.players import Player
from bounty_board.domain.pricing import Money, TicketPrice
from bounty_board.domain.prizes import PrizePicture, PrizeTier
from bounty_board.domain.products import Product, diff_products
from bounty_board.domain.store_events import StoreEvent, diff_store_events

ROOT = Path(__file__).resolve().parent.parent.parent
CRATE = Path("crates/platform/database")
FIXTURE = ROOT / CRATE / "fixtures" / "python_0015.db"
REVISION = "0015"
"""The last Python revision: the Rust app's schema baseline (docs/rust-rewrite.md, "Data hand-over")."""
T0 = dt.datetime(2026, 10, 1, 9, 30, 15, 123456, tzinfo=dt.UTC)
MADRID = ZoneInfo("Europe/Madrid")
TOKYO = ZoneInfo("Asia/Tokyo")
KOLKATA_OFFSET = dt.timezone(dt.timedelta(hours=5, minutes=30))
NEWFOUNDLAND_OFFSET = dt.timezone(-dt.timedelta(hours=3, minutes=30))
PAGE_A = "https://example.test/events/regional-a.html"
PAGE_B = "https://example.test/events/treasure-cup.html"
PAGE_GONE = "https://example.test/events/old-festival.html"
GOLDENS: dict = {}
"""None of its own: ``scripts/rust_goldens.py`` loads every module here; ``c1.py`` holds the golden."""


def at(days: float = 0, seconds: float = 0) -> dt.datetime:
    return T0 + dt.timedelta(days=days, seconds=seconds)


def _pages_and_regionals(uow: SqlUnitOfWorkFactory) -> dict[str, int]:
    pages = [
        EventPage(PAGE_A, "Regionals A — Ñandú Season", "Tournament", "2026"),
        EventPage(PAGE_B, "Treasure Cup 2026", "Tournament", "2026-2027"),
        EventPage(PAGE_GONE, "Old Festival", "Event", "2025"),
    ]
    elx = Regional(
        PAGE_A, "Europe", "Victory Road", "November 28-29, 2026", "IFA, Elx, Spain", "https://reg.test/1", ""
    )
    porto = Regional(PAGE_A, "Europe", "Ponte Games", "December 5, 2026", "Porto, Portugal", "https://reg.test/2", "")
    osaka = Regional(PAGE_B, "Asia", "Kansai Cards", "January 10, 2027", "Osaka, Japan", "", "Entries open 1 Dec")
    with uow() as u:
        u.events.apply_page_diff(diff_pages({}, {p.url: p for p in pages}), at())
        ids_a = u.events.apply_regional_diff(diff_regionals([], [elx, porto]), at())
        ids_b = u.events.apply_regional_diff(diff_regionals([], [osaka]), at())
    renamed = EventPage(PAGE_A, "Regionals A — Ñandú Season 🏴‍☠️", "Tournament", "2026")
    moved = Regional(
        PAGE_A, "Europe", "Victory Road", "December 12-13, 2026", "IFA, Elx, Spain", "https://reg.test/1", ""
    )
    with uow() as u:
        stored = u.events.stored_pages()
        u.events.apply_page_diff(diff_pages(stored, {renamed.url: renamed, PAGE_B: pages[1]}), at(1))
        u.events.add_page_changes(PAGE_A, (FieldChange("prizes", "Top 8: Pack", "Top 8: Playmat"),), at(1, 1))
        u.events.apply_regional_diff(diff_regionals(u.events.stored_regionals(PAGE_A), [moved]), at(2))
    return {"elx": ids_a[0], "porto": ids_a[1], "osaka": ids_b[0]}


def _prizes_and_prices(uow: SqlUnitOfWorkFactory, ids: dict[str, int]) -> None:
    with uow() as u:
        u.prizes.replace(
            PAGE_A, (PrizeTier("Participation", ("Booster Pack x6",)), PrizeTier("Champion", ("Playmat",)))
        )
        u.prizes.replace(PAGE_B, (PrizeTier("Top 4", ()),))
        u.prizes.replace_pictures(
            PAGE_A,
            (
                PrizePicture("Promotion Playmat", ("https://img.test/playmat.webp",)),
                PrizePicture("Event Pack Vol.9", ("https://img.test/pack.webp", "https://img.test/card1.webp")),
            ),
        )
        u.prices.put(ids["elx"], TicketPrice(Money(3800, "EUR"), checked_at=at(1)))
        u.prices.put(ids["osaka"], TicketPrice(None, checked_at=at(2)))


def _players(uow: SqlUnitOfWorkFactory, ids: dict[str, int]) -> dict[str, int]:
    alba = Player(
        first_name="Alba",
        last_name="Fictícia",
        bandai_id="0000-1111",
        username="alba_demo",
        email="alba@example.test",
        phone_country="ES",
        phone="600 000 000",
        country="Spain",
        birth_date="2000-02-29",
        email_alerts=True,
        alert_email="alerts@example.test",
        telegram_chat_id="1234",
        telegram_alerts=True,
    )
    with uow() as u:
        a = u.players.save(alba).stored_id
        b = u.players.save(Player(first_name="Bo", last_name="Demo")).stored_id
        c = u.players.save(Player(first_name="Gone")).stored_id
        u.attendance.set(ids["elx"], a, True)
        u.attendance.set(ids["elx"], b, True)
        u.attendance.set(ids["osaka"], b, True)
    with uow() as u:
        u.players.delete(c)
    return {"alba": a, "bo": b}


def _store_events() -> list[StoreEvent]:
    def event(event_id: int, starts_at: dt.datetime, **more: Any) -> StoreEvent:
        values: dict[str, Any] = {
            "id": event_id,
            "store_id": 7,
            "store_name": "Dragon Cards",
            "series": "[October 2026] OP Store Tournament Event",
            "starts_at": starts_at,
            "address": "Rúa do Príncipe 1, 36202 Vigo",
            "coordinates": Coordinates(42.231, -8.712),
            "entry_fee": Money(500, "EUR"),
            "capacity": 16,
            "lottery": False,
            "registration_opens_at": None,
            "store_link": "https://dragon.test",
        }
        return StoreEvent(**{**values, **more})

    return [
        event(101, dt.datetime(2026, 10, 10, 17, 0, tzinfo=MADRID), registration_opens_at=at(-2), listed_at=at(-9)),
        event(102, dt.datetime(2026, 10, 24, 11, 30, tzinfo=MADRID), entry_fee=None, coordinates=None, capacity=None),
        event(
            201,
            dt.datetime(2026, 11, 3, 18, 0, tzinfo=TOKYO),
            store_id=9,
            store_name="Kansai Cards",
            series="Pre-release Event [OP-14]",
            address="1-1 Namba, Osaka",
            coordinates=Coordinates(34.6661, 135.5001),
            entry_fee=Money(1500, "JPY"),
            lottery=True,
            store_link="",
        ),
        event(301, dt.datetime(2026, 10, 12, 19, 0, tzinfo=KOLKATA_OFFSET), store_id=11, store_name="Chai & Cards"),
        event(
            302, dt.datetime(2026, 10, 13, 9, 15, tzinfo=NEWFOUNDLAND_OFFSET), store_id=11, store_name="Chai & Cards"
        ),
        event(303, dt.datetime(2026, 10, 14, 20, 0, tzinfo=dt.UTC), store_id=11, store_name="Chai & Cards"),
    ]


def _store_data(uow: SqlUnitOfWorkFactory, players: dict[str, int]) -> None:
    events = _store_events()
    with uow() as u:
        u.store_events.apply_diff(diff_store_events(u.store_events.stored(), events, lambda _: False), at())
    again = [
        replace(e, entry_fee=Money(700, "EUR"), store_name="Dragon Cards Vigo") if e.id == 101 else e
        for e in events
        if e.id != 102
    ]
    with uow() as u:
        diff = diff_store_events(u.store_events.stored(), again, lambda e: e.id in {102})
        u.store_events.apply_diff(diff, at(1))
    with uow() as u:
        u.auto_entries.arm(players["alba"], 101, at(0, 5))
        u.auto_entries.arm(players["bo"], 101, at(0, 2))
        u.auto_entries.arm(players["bo"], 201, at(0, 2))
        u.auto_entry_rules.save(
            AutoEntryRule(players["alba"], RuleScope.STORE, 7, frozenset({0, 4}), frozenset({"Store Tournament"}))
        )
        u.auto_entry_rules.save(
            AutoEntryRule(players["alba"], RuleScope.RADIUS, None, frozenset(), frozenset(), position=1)
        )
        u.auto_entry_rules.save(AutoEntryRule(players["bo"], kinds=frozenset({"Pre-release", "Other"})))
        u.auto_entry_rules.skip(players["bo"], 301)


def _products(uow: SqlUnitOfWorkFactory) -> None:
    op18 = Product(
        "https://example.test/products/op18.html",
        "BOOSTER PACK -THE DOMINANCE OF GOD- [OP-18]",
        "boosters",
        dt.date(2026, 11, 20),
        "USD $4.99 per pack",
        "https://example.test/img/op18.webp",
        ("PREMIUM BANDAI", "Official Shops Exclusive"),
    )
    deck = Product("https://example.test/products/st30.html", "STARTER DECK [ST-30]", "decks", None, "", "", ())
    news = Product("https://example.test/products/eb05.html", "EXTRA BOOSTER [EB-05]", "boosters", None, "", "", ())
    with uow() as u:
        u.products.apply_diff(diff_products([], [op18, deck, news]), at(), {news.key})
    moved = replace(op18, release_date=dt.date(2026, 12, 4), tags=("PREMIUM BANDAI",))
    with uow() as u:
        u.products.apply_diff(diff_products(u.products.stored(), [moved, deck, news]), at(3))


def _notifications(uow: SqlUnitOfWorkFactory, ids: dict[str, int]) -> None:
    with uow() as u:
        first = u.notifications.add(
            NewNotification("reminder", "SOON", "Elx this weekend", "https://reg.test/1", regional_id=ids["elx"]), at()
        )
        u.notifications.add_delivery(first, Delivery("toast", True, ""), at())
        u.notifications.add_delivery(first, Delivery("email", False, "smtp down"), at())
        u.notifications.add_delivery(first, Delivery("email → #1", True, ""), at(0, 1))
        u.notifications.add(NewNotification("site_warning", "Page", "unread venue", PAGE_B, page_url=PAGE_B), at(1))
        u.notifications.add(NewNotification("store_reminder", "Store", "body", store_event_id=101), at(1, 30))
        u.notifications.mark_all_read(at(2))
        stored = u.products.stored()
        u.notifications.add(NewNotification("product_released", "OP-18", "out", product_id=stored[0].id), at(3))
        u.notifications.add(NewNotification("summary", "Hi — ✓", "line one\nline two"), at(3, 0.5))


def _runs_and_venues(uow: SqlUnitOfWorkFactory) -> None:
    with uow() as u:
        failed = u.runs.start(at())
        u.runs.finish(failed, RunOutcome(ok=False, error="TCG+ unreachable"), at(0, 3))
        good = u.runs.start(at(1))
        u.runs.finish(good, RunOutcome(True, 3, 3, 2, "", store_events_found=6), at(1, 40))
        u.runs.start(at(4))
        u.venues.put("Porto, Portugal", Place(Coordinates(41.1496, -8.611), "PT"), at())
        u.venues.put("IFA, Elx, Spain", Place(Coordinates(38.2669, -0.6981)), at())
        u.venues.put("Nowhere, Atlantis", None, at(1))


def _legacy_rows(path: Path) -> None:
    """Rows only older versions wrote: a venue looked up before countries were kept, a run that finished without
    a verdict."""
    connection = sqlite3.connect(path)
    try:
        with connection:
            connection.execute(
                "INSERT INTO venue_location (query, latitude, longitude, looked_up_at, country)"
                " VALUES ('Vigo, Spain', 42.2406, -8.7207, '2026-09-01 08:00:00.000000', NULL)"
            )
            connection.execute(
                "INSERT INTO check_run (started_at, finished_at, ok, pages_found, regionals_found, alerts, error,"
                " store_events_found) VALUES ('2026-09-02 08:00:00.000000', '2026-09-02 08:01:00.000000', NULL,"
                " 0, 0, 0, '', 0)"
            )
    finally:
        connection.close()


def build_fixture(path: Path) -> None:
    """A database at the last Python revision, filled with demo data through the Python repositories."""
    if head_revisions() != {REVISION}:
        raise SystemExit(
            f"the last Python revision is {head_revisions()}, not {REVISION}: update REVISION and the crate"
        )
    path.parent.mkdir(parents=True, exist_ok=True)
    for stale in (path, path.with_name(path.name + "-wal"), path.with_name(path.name + "-shm")):
        stale.unlink(missing_ok=True)
    engine = make_engine(path)
    try:
        migrate(engine)
        uow = SqlUnitOfWorkFactory(engine)
        ids = _pages_and_regionals(uow)
        _prizes_and_prices(uow, ids)
        players = _players(uow, ids)
        _store_data(uow, players)
        _products(uow)
        _notifications(uow, ids)
        _runs_and_venues(uow)
    finally:
        engine.dispose()
    _legacy_rows(path)
    connection = sqlite3.connect(path)
    try:
        connection.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    finally:
        connection.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Build the Python-made database the Rust hand-over test opens.")
    parser.add_argument("--build-fixture", action="store_true", help=f"write {FIXTURE.relative_to(ROOT)}")
    if not parser.parse_args(sys.argv[1:]).build_fixture:
        parser.print_help()
        sys.exit(2)
    build_fixture(FIXTURE)
    print(f"wrote {FIXTURE.relative_to(ROOT)}")
