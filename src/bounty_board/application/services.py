#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.514286
Revised: 2026/10/05 11:14:41.989315

Everything the UI may use, in one bundle. Built by ``bootstrap.container``.
"""

from dataclasses import dataclass
from pathlib import Path

from bounty_board.application.board import Board
from bounty_board.application.geocode_venues import GeocodeVenues
from bounty_board.application.notification_setup import NotificationSetup
from bounty_board.application.players import Players
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.scheduler import Scheduler
from bounty_board.application.startup import StartAtLogon
from bounty_board.application.ticket_prices import TicketPrices


@dataclass(frozen=True, slots=True)
class AppServices:
    board: Board
    scheduler: Scheduler
    settings: SettingsRepository
    geocoding: GeocodeVenues
    prices: TicketPrices
    players: Players
    notification_setup: NotificationSetup
    start_at_logon: StartAtLogon
    data_dir: Path
