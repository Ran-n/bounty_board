#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.733994
Revised: 2026/10/05 11:14:42.252875

Composition root: the only place that knows every concrete adapter and wires
them into the use cases.
"""

import logging
from dataclasses import dataclass
from pathlib import Path

import httpx
from sqlalchemy import Engine

from bounty_board.adapters.keyring_vault import KeyringVault
from bounty_board.adapters.nominatim.geocoder import NominatimGeocoder
from bounty_board.adapters.notifiers.email_smtp import EmailNotifier
from bounty_board.adapters.notifiers.telegram import TelegramNotifier
from bounty_board.adapters.notifiers.toast import ToastNotifier
from bounty_board.adapters.official_site.client import SiteClient
from bounty_board.adapters.official_site.source import OfficialSite
from bounty_board.adapters.settings_json import JsonSettingsRepository
from bounty_board.adapters.sqlite.db import make_engine, migrate
from bounty_board.adapters.sqlite.unit_of_work import SqlUnitOfWorkFactory
from bounty_board.adapters.ticket_pages import HttpTicketPages
from bounty_board.adapters.windows.autostart import RegistryAutostart
from bounty_board.application.board import Board
from bounty_board.application.check_site import CheckSite
from bounty_board.application.clock import utc_now
from bounty_board.application.dispatch import Dispatcher
from bounty_board.application.geocode_venues import GeocodeVenues
from bounty_board.application.notification_setup import NotificationSetup
from bounty_board.application.players import Players
from bounty_board.application.scheduler import Scheduler
from bounty_board.application.services import AppServices
from bounty_board.application.startup import StartAtLogon
from bounty_board.application.ticket_prices import TicketPrices
from bounty_board.application.timed_alerts import TimedAlerts

logger = logging.getLogger("bounty_board.bootstrap.container")


@dataclass(slots=True)
class Container:
    services: AppServices
    engine: Engine
    http: httpx.Client

    def close(self) -> None:
        """Stop background work and release resources. Safe to call more than once."""
        self.services.scheduler.stop()
        self.http.close()
        self.engine.dispose()
        logger.info("resources released")


def build(data_dir: Path, db_file: Path, settings_file: Path) -> Container:
    engine = make_engine(db_file)
    migrate(engine)
    uow = SqlUnitOfWorkFactory(engine)
    http = httpx.Client()
    settings = JsonSettingsRepository(settings_file)
    vault = KeyringVault()
    source = OfficialSite(SiteClient(http))
    telegram = TelegramNotifier(vault, http)
    dispatcher = Dispatcher(
        uow, [ToastNotifier(), EmailNotifier(vault), telegram], settings, utc_now, fallback_link=source.events_url
    )
    timed = TimedAlerts(uow, settings, utc_now)
    check = CheckSite(uow, source, dispatcher, timed, settings, utc_now)
    geocoding = GeocodeVenues(uow, NominatimGeocoder(http), settings, utc_now)
    prices = TicketPrices(uow, HttpTicketPages(http), utc_now)
    scheduler = Scheduler(uow, check, timed, dispatcher, geocoding, prices, settings, utc_now)
    services = AppServices(
        board=Board(uow, settings, utc_now),
        scheduler=scheduler,
        settings=settings,
        geocoding=geocoding,
        prices=prices,
        players=Players(uow, utc_now),
        notification_setup=NotificationSetup(dispatcher, vault, telegram, settings),
        start_at_logon=StartAtLogon(RegistryAutostart(), settings),
        data_dir=data_dir,
    )
    logger.info("services built (database %s)", db_file)
    return Container(services, engine, http)
