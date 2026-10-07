#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:30.189870
Revised: 2026/10/07 10:04:01.268767

Shared fixtures: a real migrated SQLite database per test, fakes for every
other port, the saved HTML pages of the official site, and ``wired``: the
use cases connected to all of those.
"""

import datetime as dt
import os
import tempfile
from dataclasses import dataclass
from pathlib import Path

# Nothing in the suite may touch the real app data folder.
os.environ["BOUNTY_BOARD_HOME"] = tempfile.mkdtemp(prefix="bounty-board-tests-")

import pytest  # noqa: E402

from bounty_board import i18n  # noqa: E402
from bounty_board.adapters.sqlite.db import make_engine, migrate  # noqa: E402
from bounty_board.adapters.sqlite.unit_of_work import SqlUnitOfWorkFactory  # noqa: E402
from bounty_board.application.board import Board  # noqa: E402
from bounty_board.application.check_site import CheckSite  # noqa: E402
from bounty_board.application.dispatch import Dispatcher  # noqa: E402
from bounty_board.application.geocode_venues import GeocodeVenues  # noqa: E402
from bounty_board.application.prize_pictures import PrizePictures  # noqa: E402
from bounty_board.application.scheduler import Scheduler  # noqa: E402
from bounty_board.application.store_events import StoreEvents  # noqa: E402
from bounty_board.application.ticket_prices import TicketPrices  # noqa: E402
from bounty_board.application.timed_alerts import TimedAlerts  # noqa: E402
from tests.fakes import (  # noqa: E402
    EVENTS_URL,
    FakeClock,
    FakeGeocoder,
    FakeNotifier,
    FakePictureFiles,
    FakeSettings,
    FakeSource,
    FakeStoreSource,
    FakeTicketPages,
)

FIXTURES = Path(__file__).parent / "fixtures"
START = dt.datetime(2026, 10, 4, 10, 0, tzinfo=dt.UTC)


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
    notifier: FakeNotifier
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
    scheduler: Scheduler


@pytest.fixture
def wired(uow, settings, clock):
    source, notifier, geocoder = FakeSource(), FakeNotifier(), FakeGeocoder()
    store_source = FakeStoreSource()
    stores = StoreEvents(uow, store_source, settings, clock)
    dispatcher = Dispatcher(uow, [notifier], settings, clock, fallback_link=EVENTS_URL)
    timed = TimedAlerts(uow, settings, clock, also=(stores,))
    check = CheckSite(uow, source, stores, dispatcher, timed, settings, clock)
    geocoding = GeocodeVenues(uow, geocoder, settings, clock)
    ticket_pages = FakeTicketPages()
    prices = TicketPrices(uow, ticket_pages, clock)
    picture_files = FakePictureFiles()
    pictures = PrizePictures(uow, picture_files)
    scheduler = Scheduler(
        uow, check, timed, dispatcher, geocoding, prices, pictures, settings, clock, tick_seconds=0.01
    )
    return Wired(
        source=source,
        store_source=store_source,
        stores=stores,
        notifier=notifier,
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
        scheduler=scheduler,
    )
