#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.514286
Revised: 2026/11/21 19:17:21.539883

Everything the UI may use, in one bundle. Built by ``bootstrap.container``.
"""

from dataclasses import dataclass
from pathlib import Path

from bounty_board.application.auto_entries import AutoEntries
from bounty_board.application.auto_entry_rules import AutoEntryRules
from bounty_board.application.board import Board
from bounty_board.application.browsers import Browsers
from bounty_board.application.diagnostics import Diagnostics
from bounty_board.application.geocode_venues import GeocodeVenues
from bounty_board.application.licence import Licence, LicenceChecks
from bounty_board.application.notification_setup import NotificationSetup
from bounty_board.application.players import Players
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.prize_pictures import PrizePictures
from bounty_board.application.product_pictures import ProductPictures
from bounty_board.application.products import Products
from bounty_board.application.scheduler import Scheduler
from bounty_board.application.startup import StartAtLogon
from bounty_board.application.store_entries import StoreEntries
from bounty_board.application.store_event_details import StoreEventPages
from bounty_board.application.store_events import StoreEvents
from bounty_board.application.ticket_prices import TicketPrices
from bounty_board.application.updates import UpdateChecker, UpdateInstall


@dataclass(frozen=True, slots=True)
class AppServices:
    board: Board
    scheduler: Scheduler
    settings: SettingsRepository
    geocoding: GeocodeVenues
    prices: TicketPrices
    pictures: PrizePictures
    players: Players
    stores: StoreEvents
    store_pages: StoreEventPages
    products: Products
    product_pictures: ProductPictures
    entries: StoreEntries
    auto_entries: AutoEntries
    auto_entry_rules: AutoEntryRules
    notification_setup: NotificationSetup
    start_at_logon: StartAtLogon
    browsers: Browsers
    diagnostics: Diagnostics
    licence: Licence
    licence_checks: LicenceChecks
    updates: UpdateChecker
    installs: UpdateInstall
    data_dir: Path
    log_dir: Path
    log_level_env: str | None
    """What ``LOG_LEVEL`` set (it wins over the Detailed log switch); ``None`` when unset."""
