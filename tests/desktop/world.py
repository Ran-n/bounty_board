#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:44.764768
Revised: 2026/10/19 13:05:16.746341

The app's services for desktop tests: the same wiring as
``bootstrap.container`` but with every network port replaced by the test
fakes, filled with a small fixed world (tournaments, store events, products,
placed venues), on a real SQLite file and a real ``settings.json`` in the
throwaway data folder. The clock stands still at ``tests.fakes.START``,
so what the window shows doesn't depend on the day the tests run.

Alerts are written to ``sent.jsonl`` in the data folder instead of being
sent, and pictures come from an offline HTTP transport through the real
picture adapter. A test can make the next check find one more tournament by creating
``NEW_TOURNAMENT_FLAG`` there.
"""

import datetime as dt
import io
import json
import logging
import threading
from dataclasses import asdict, dataclass
from pathlib import Path

import httpx
from PIL import Image
from sqlalchemy import Engine

from bounty_board.adapters.picture_files import HttpPictureFiles
from bounty_board.adapters.settings_json import JsonSettingsRepository
from bounty_board.adapters.sqlite.db import make_engine, migrate
from bounty_board.adapters.sqlite.unit_of_work import SqlUnitOfWorkFactory
from bounty_board.application.board import Board
from bounty_board.application.browsers import Browsers
from bounty_board.application.check_site import CheckSite
from bounty_board.application.diagnostics import Diagnostics
from bounty_board.application.dispatch import Dispatcher
from bounty_board.application.geocode_venues import GeocodeVenues
from bounty_board.application.notification_setup import NotificationSetup
from bounty_board.application.players import Players
from bounty_board.application.ports.notify import Message
from bounty_board.application.ports.site import RegionalsPage
from bounty_board.application.prize_pictures import PrizePictures
from bounty_board.application.product_pictures import ProductPictures
from bounty_board.application.products import Products
from bounty_board.application.scheduler import Scheduler
from bounty_board.application.services import AppServices
from bounty_board.application.startup import StartAtLogon
from bounty_board.application.store_entries import StoreEntries
from bounty_board.application.store_event_details import StoreEventPages
from bounty_board.application.store_events import StoreEvents
from bounty_board.application.ticket_prices import TicketPrices
from bounty_board.application.timed_alerts import TimedAlerts
from bounty_board.bootstrap.logging_setup import level_from_env
from bounty_board.bootstrap.run_header import header_lines
from bounty_board.domain.preferences import Settings
from bounty_board.domain.store_event_details import LoggedChange
from tests.fakes import (
    EVENTS_URL,
    FAR,
    HOME,
    NEAR,
    REG_URL,
    START,
    TOWN,
    FakeAutostart,
    FakeBrowserCatalog,
    FakeChatFinder,
    FakeClock,
    FakeGeocoder,
    FakeProductSource,
    FakeSignInWindow,
    FakeSource,
    FakeStoreEventDetails,
    FakeStoreSource,
    FakeTcgPlusApi,
    FakeTicketPages,
    FakeVault,
    page,
    product,
    regional,
    store_event,
    store_event_details,
)

logger = logging.getLogger("bounty_board.tests.world")

SENT_FILE = "sent.jsonl"
NEW_TOURNAMENT_FLAG = "new_tournament"
NEW_TOURNAMENT = "Late Entry Cup"
FEST_URL = "https://example.test/events/fest.html"
PRIZE_COLOUR = (200, 120, 40)
PRODUCT_COLOUR = (40, 120, 200)
"""Every prize and product picture is a plain square of its colour, easy to find on screen."""

TOURNAMENTS = (
    regional(
        organizer="Porto Masters", date_text="October 24, 2026", venue="Porto, Portugal", link="https://reg.test/1"
    ),
    regional(
        organizer="Bordeaux Open", date_text="November 7-8, 2026", venue="Bordeaux, France", link="https://reg.test/2"
    ),
    regional(organizer="Sydney Cup", region="Oceania", date_text="October 20, 2026", venue="Sydney, Australia"),
)
VENUES = {
    "Porto, Portugal": (41.1579, -8.6291, "pt"),
    "Bordeaux, France": (44.8378, -0.5792, "fr"),
    "Sydney, Australia": (-33.8688, 151.2093, "au"),
    "Madrid, Spain": (40.4168, -3.7038, "es"),
}
STORE_EVENTS = (
    store_event(event_id=101, store_id=7, store_name="Dragon Cards", where=NEAR),
    store_event(
        event_id=102,
        store_id=8,
        store_name="Pontevedra Games",
        where=TOWN,
        starts_at=dt.datetime(2026, 10, 17, 11, 0, tzinfo=dt.UTC),
        capacity=32,
    ),
    store_event(
        event_id=103,
        store_id=9,
        store_name="Coruña Duel Hall",
        where=FAR,
        starts_at=dt.datetime(2026, 10, 24, 16, 0, tzinfo=dt.UTC),
        lottery=True,
    ),
)
STORE_EVENT_PAGES = (
    store_event_details(
        101,
        applicants=12,
        changes=(
            LoggedChange(
                dt.datetime(2026, 9, 30, 15, 35, tzinfo=dt.UTC),
                "starts_at",
                "Sat 03 Oct 2026 10:30",
                "Sat 10 Oct 2026 17:00",
            ),
        ),
    ),
    store_event_details(102, applicants=32, capacity=32, full=True),
)
"""What each store event's Details show; 103 has no page, so its Details show the read failing."""
PRODUCTS = (
    product(),
    product(
        link="https://example.test/products/st30.html",
        title="STARTER DECK -SEA EMPERORS- [ST-30]",
        category="decks",
        release_date=dt.date(2026, 10, 30),
        price="USD $11.99",
        tags=("NEW",),
    ),
    product(
        link="https://example.test/products/sleeves.html",
        title="OFFICIAL CARD SLEEVE 15",
        category="supplies",
        release_date=dt.date(2026, 9, 12),
        price="USD $8.99",
    ),
)


def seeded_settings(s: Settings) -> None:
    """The world's starting settings: English, home in Vigo, toasts off (alerts go to ``SENT_FILE``)."""
    s.language = "en"
    s.toast_enabled = False
    s.home = HOME
    s.regions = ["Europe", "Oceania"]


class StagedSource(FakeSource):
    """The official site; one more tournament appears once ``NEW_TOURNAMENT_FLAG`` exists in the data folder."""

    def __init__(self, home: Path) -> None:
        super().__init__()
        self._flag = home / NEW_TOURNAMENT_FLAG
        self.pages = [page(), page(FEST_URL, title="Fest London")]
        self.regionals = {REG_URL: list(TOURNAMENTS)}

    def fetch_regionals(self, page_url: str) -> RegionalsPage:
        found = super().fetch_regionals(page_url)
        if page_url == REG_URL and self._flag.exists():
            extra = regional(organizer=NEW_TOURNAMENT, date_text="December 5, 2026", venue="Madrid, Spain")
            return RegionalsPage([*found.regionals, extra], found.prizes, found.pictures, found.missed)
        return found


class FileNotifier:
    """Writes each alert as one JSON line to ``SENT_FILE``, where a test can read it."""

    channel = "test"

    def __init__(self, path: Path) -> None:
        self._path = path

    def is_enabled(self, settings: Settings) -> bool:
        return True

    def send(self, message: Message, settings: Settings) -> None:
        with self._path.open("a", encoding="utf-8") as f:
            f.write(json.dumps(asdict(message)) + "\n")


def picture_server(colour: tuple[int, int, int]) -> httpx.Client:
    """An HTTP client whose every download is a plain square of ``colour``, for the real picture adapter."""
    square = io.BytesIO()
    Image.new("RGB", (240, 240), colour).save(square, format="PNG")
    content = square.getvalue()
    return httpx.Client(transport=httpx.MockTransport(lambda _: httpx.Response(200, content=content)))


@dataclass(slots=True)
class World:
    services: AppServices
    engine: Engine
    clients: tuple[httpx.Client, ...]

    def close(self) -> None:
        self.services.scheduler.stop()
        for client in self.clients:
            client.close()
        self.engine.dispose()


def build(home: Path) -> World:
    engine = make_engine(home / "bounty_board.db")
    migrate(engine)
    uow = SqlUnitOfWorkFactory(engine)
    clock = FakeClock(START)
    settings = JsonSettingsRepository(home / "settings.json")
    source = StagedSource(home)
    store_source = FakeStoreSource()
    store_source.returns(*STORE_EVENTS)
    product_source = FakeProductSource()
    product_source.result = list(PRODUCTS)
    stores = StoreEvents(uow, store_source, settings, clock)
    products = Products(uow, product_source, settings, clock)
    dispatcher = Dispatcher(uow, [FileNotifier(home / SENT_FILE)], settings, clock, fallback_link=EVENTS_URL)
    timed = TimedAlerts(uow, settings, clock, also=(stores, products))
    check = CheckSite(uow, source, stores, products, dispatcher, timed, settings, clock)
    geocoding = GeocodeVenues(uow, FakeGeocoder(VENUES), settings, clock)
    prices = TicketPrices(uow, FakeTicketPages(), clock)
    prize_server, product_server = picture_server(PRIZE_COLOUR), picture_server(PRODUCT_COLOUR)
    pictures = PrizePictures(uow, HttpPictureFiles(home / "prize_pictures", prize_server))
    product_files = HttpPictureFiles(home / "product_pictures", product_server, kind="product picture")
    product_pictures = ProductPictures(uow, product_files, products)
    entries = StoreEntries(FakeTcgPlusApi(), FakeSignInWindow(), FakeVault(), uow, clock)
    store_details = FakeStoreEventDetails()
    store_details.pages = {p.event_id: p for p in STORE_EVENT_PAGES}
    scheduler = Scheduler(
        uow,
        check,
        timed,
        dispatcher,
        geocoding,
        prices,
        pictures,
        products,
        stores,
        settings,
        clock,
        tick_seconds=0.5,
        also=(("product pictures", product_pictures.fill_missing), ("TCG+ entries", entries.refresh)),
    )
    services = AppServices(
        board=Board(uow, settings, clock),
        scheduler=scheduler,
        settings=settings,
        geocoding=geocoding,
        prices=prices,
        pictures=pictures,
        players=Players(uow, clock),
        stores=stores,
        store_pages=StoreEventPages(store_details, clock),
        products=products,
        product_pictures=product_pictures,
        entries=entries,
        notification_setup=NotificationSetup(dispatcher, FakeVault(), FakeChatFinder("5"), settings),
        start_at_logon=StartAtLogon(FakeAutostart(), settings),
        browsers=Browsers(FakeBrowserCatalog(), settings),
        diagnostics=Diagnostics(settings, uow, home / "logs", lambda: header_lines(home, level_from_env())),
        data_dir=home,
        log_dir=home / "logs",
        log_level_env=level_from_env(),
    )
    return World(services, engine, (prize_server, product_server))


def fill(s: AppServices) -> None:
    """First start only: settings, one check and every lookup, so each tab has something to show."""
    s.settings.update(seeded_settings)
    s.scheduler.run_once()
    if not s.scheduler.wait_for_lookups(30):  # the check started them on their own thread; don't race it
        logger.warning("lookups still running after 30 s; filling the rest here")
    never = threading.Event()
    for lookup in (s.geocoding, s.pictures, s.product_pictures):
        lookup.fill_missing(never)
    logger.info("world filled")
