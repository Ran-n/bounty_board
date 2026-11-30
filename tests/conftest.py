#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:30.189870
Revised: 2026/11/15 00:18:18.569032

Shared fixtures: a real migrated SQLite database per test, fakes for every
other port, the saved HTML pages of the official site, and ``wired``: the
use cases connected to all of those.
"""

import atexit
import os
import shutil
import tempfile
from dataclasses import dataclass
from pathlib import Path

# Nothing in the suite may touch the real app data folder.
os.environ["BOUNTY_BOARD_HOME"] = tempfile.mkdtemp(prefix="bounty-board-tests-")
atexit.register(shutil.rmtree, os.environ["BOUNTY_BOARD_HOME"], ignore_errors=True)  # one folder per run otherwise

import pytest  # noqa: E402

from bounty_board import i18n  # noqa: E402
from bounty_board.adapters.sqlite.db import make_engine, migrate  # noqa: E402
from bounty_board.adapters.sqlite.unit_of_work import SqlUnitOfWorkFactory  # noqa: E402
from bounty_board.application.alert_pictures import AlertPictures  # noqa: E402
from bounty_board.application.board import Board  # noqa: E402
from bounty_board.application.check_site import CheckSite  # noqa: E402
from bounty_board.application.dispatch import Dispatcher  # noqa: E402
from bounty_board.application.geocode_venues import GeocodeVenues  # noqa: E402
from bounty_board.application.player_alerts import PlayerAlerts  # noqa: E402
from bounty_board.application.prize_pictures import PrizePictures  # noqa: E402
from bounty_board.application.product_pictures import ProductPictures  # noqa: E402
from bounty_board.application.products import Products  # noqa: E402
from bounty_board.application.scheduler import Scheduler  # noqa: E402
from bounty_board.application.store_entries import StoreEntries  # noqa: E402
from bounty_board.application.store_event_details import StoreEventPages  # noqa: E402
from bounty_board.application.store_events import StoreEvents  # noqa: E402
from bounty_board.application.ticket_prices import TicketPrices  # noqa: E402
from bounty_board.application.timed_alerts import TimedAlerts  # noqa: E402
from tests.fakes import (  # noqa: E402
    EVENTS_URL,
    START,
    FakeClock,
    FakeGeocoder,
    FakeNotifier,
    FakePictureFiles,
    FakeProductSource,
    FakeSettings,
    FakeSignInWindow,
    FakeSource,
    FakeStoreEventDetails,
    FakeStoreSource,
    FakeTcgPlusApi,
    FakeTicketPages,
    FakeVault,
)

FIXTURES = Path(__file__).parent / "fixtures"


@pytest.fixture(autouse=True)
def english():
    """Every test starts in English, whatever the machine's language, and leaves it so."""
    i18n.configure(i18n.DEFAULT)
    i18n.choose(i18n.SYSTEM)
    yield
    i18n.configure(i18n.DEFAULT)
    i18n.choose(i18n.SYSTEM)


@pytest.fixture
def engine(tmp_path):
    engine = make_engine(tmp_path / "test.db")
    migrate(engine)
    yield engine
    engine.dispose()


@pytest.fixture
def uow(engine):
    return SqlUnitOfWorkFactory(engine)


@pytest.fixture
def clock():
    return FakeClock(START)


@pytest.fixture
def settings():
    return FakeSettings()


@pytest.fixture
def fixture_html():
    def read(name: str) -> str:
        return (FIXTURES / name).read_text(encoding="utf-8")

    return read


@dataclass
class Wired:
    source: FakeSource
    store_source: FakeStoreSource
    stores: StoreEvents
    product_source: FakeProductSource
    products: Products
    notifier: FakeNotifier
    player_email: FakeNotifier
    """Sends a player their own alerts by email."""
    player_telegram: FakeNotifier
    """Sends a player their own alerts on Telegram."""
    geocoder: FakeGeocoder
    dispatcher: Dispatcher
    timed: TimedAlerts
    check: CheckSite
    board: Board
    geocoding: GeocodeVenues
    ticket_pages: FakeTicketPages
    prices: TicketPrices
    picture_files: FakePictureFiles
    pictures: PrizePictures
    product_picture_files: FakePictureFiles
    product_pictures: ProductPictures
    scheduler: Scheduler
    tcg_plus: FakeTcgPlusApi
    sign_in_window: FakeSignInWindow
    vault: FakeVault
    entries: StoreEntries
    store_details: FakeStoreEventDetails
    store_pages: StoreEventPages


@pytest.fixture
def wired(uow, settings, clock):
    source, notifier, geocoder = FakeSource(), FakeNotifier(), FakeGeocoder()
    store_source = FakeStoreSource()
    tcg_plus, vault = FakeTcgPlusApi(), FakeVault()
    sign_in_window = FakeSignInWindow()
    entries = StoreEntries(tcg_plus, sign_in_window, vault, uow, clock)
    stores = StoreEvents(uow, store_source, settings, clock, entries)
    store_details = FakeStoreEventDetails()
    product_source = FakeProductSource()
    products = Products(uow, product_source, settings, clock)
    player_email, player_telegram = FakeNotifier("email"), FakeNotifier("telegram")
    dispatcher = Dispatcher(
        uow,
        [notifier],
        settings,
        clock,
        fallback_link=EVENTS_URL,
        players=PlayerAlerts(uow, [player_email, player_telegram], entries),
        pictures=AlertPictures(uow),
    )
    timed = TimedAlerts(uow, settings, clock, also=(stores, products))
    check = CheckSite(uow, source, stores, products, dispatcher, timed, settings, clock)
    geocoding = GeocodeVenues(uow, geocoder, settings, clock)
    ticket_pages = FakeTicketPages()
    prices = TicketPrices(uow, ticket_pages, clock)
    picture_files = FakePictureFiles()
    pictures = PrizePictures(uow, picture_files)
    product_picture_files = FakePictureFiles()
    product_pictures = ProductPictures(uow, product_picture_files, products)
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
        tick_seconds=0.01,
        first=(("TCG+ entries", entries.refresh),),
        also=(("product pictures", product_pictures.fill_missing),),
    )
    yield Wired(
        source=source,
        store_source=store_source,
        stores=stores,
        product_source=product_source,
        products=products,
        notifier=notifier,
        player_email=player_email,
        player_telegram=player_telegram,
        geocoder=geocoder,
        dispatcher=dispatcher,
        timed=timed,
        check=check,
        board=Board(uow, settings, clock),
        geocoding=geocoding,
        ticket_pages=ticket_pages,
        prices=prices,
        picture_files=picture_files,
        pictures=pictures,
        product_picture_files=product_picture_files,
        product_pictures=product_pictures,
        scheduler=scheduler,
        tcg_plus=tcg_plus,
        sign_in_window=sign_in_window,
        vault=vault,
        entries=entries,
        store_details=store_details,
        store_pages=StoreEventPages(store_details, clock),
    )
    # as the app's close: background lookups a check started end before the engine is disposed
    scheduler.stop(timeout=5)
    assert scheduler.wait_for_lookups(0)
