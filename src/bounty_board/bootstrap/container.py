#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.733994
Revised: 2026/11/21 19:17:21.092812

Composition root: the only place that knows every concrete adapter and wires
them into the use cases.
"""

import logging
import os
import platform
from dataclasses import dataclass
from pathlib import Path

import httpx
from sqlalchemy import Engine

from bounty_board import i18n
from bounty_board.adapters import http_retry
from bounty_board.adapters.clavren.crypto import Ed25519Crypto
from bounty_board.adapters.clavren.server import HttpLicenceServer
from bounty_board.adapters.clavren.store import FileLicenceStore
from bounty_board.adapters.github_releases import DEFAULT_URL, RELEASES_ENV, GitHubReleases
from bounty_board.adapters.http_identity import APP_VERSION
from bounty_board.adapters.keyring_vault import KeyringVault, native_backend
from bounty_board.adapters.nominatim.geocoder import NominatimGeocoder
from bounty_board.adapters.notifiers.email_smtp import EmailNotifier
from bounty_board.adapters.notifiers.photos import SavedPhotos
from bounty_board.adapters.notifiers.telegram import TelegramNotifier
from bounty_board.adapters.notifiers.toast import ToastNotifier
from bounty_board.adapters.official_site.client import SiteClient
from bounty_board.adapters.official_site.source import OfficialSite
from bounty_board.adapters.page_window import READ_PAGE_FLAG, PageWindow
from bounty_board.adapters.picture_files import HttpPictureFiles
from bounty_board.adapters.release_signing import TRUSTED_RELEASE_KEYS
from bounty_board.adapters.settings_json import JsonSettingsRepository
from bounty_board.adapters.sqlite.db import make_engine, migrate
from bounty_board.adapters.sqlite.unit_of_work import SqlUnitOfWorkFactory
from bounty_board.adapters.system_locale import system_locale_tag
from bounty_board.adapters.tcg_plus.account import TcgPlusAccounts
from bounty_board.adapters.tcg_plus.details import TcgPlusEventDetails
from bounty_board.adapters.tcg_plus.sign_in_window import SIGN_IN_FLAG, AppSignInWindow
from bounty_board.adapters.tcg_plus.source import TcgPlusEvents
from bounty_board.adapters.ticket_pages import HttpTicketPages
from bounty_board.adapters.update_download import ZipDownloader
from bounty_board.adapters.windows.autostart import RegistryAutostart
from bounty_board.adapters.windows.browsers import RegistryBrowsers
from bounty_board.adapters.windows.self_launch import app_argv
from bounty_board.adapters.windows.update_install import WindowsUpdateInstaller
from bounty_board.application.alert_pictures import AlertPictures
from bounty_board.application.auto_entries import AutoEntries
from bounty_board.application.auto_entry_rules import AutoEntryRules
from bounty_board.application.board import Board
from bounty_board.application.browsers import Browsers
from bounty_board.application.check_site import CheckSite
from bounty_board.application.clock import utc_now
from bounty_board.application.diagnostics import Diagnostics
from bounty_board.application.dispatch import Dispatcher
from bounty_board.application.geocode_venues import GeocodeVenues
from bounty_board.application.licence import Licence, LicenceChecks, LicenceConfig
from bounty_board.application.notification_setup import NotificationSetup
from bounty_board.application.player_alerts import PlayerAlerts
from bounty_board.application.players import Players
from bounty_board.application.ports.settings import SettingsRepository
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
from bounty_board.application.updates import UpdateChecker, UpdateInstall
from bounty_board.bootstrap import logging_setup, paths, run_header
from bounty_board.ui.views.player_account import sign_in_window_look

logger = logging.getLogger("bounty_board.bootstrap.container")

LICENCE_PRODUCT = "bounty-board"
"""The product's code in Clavren."""
LICENCE_FILE = "licence.dat"
MACHINES = {"amd64": "x86_64", "x86_64": "x86_64", "arm64": "aarch64", "aarch64": "aarch64"}


@dataclass(slots=True)
class Container:
    services: AppServices
    engine: Engine
    http: httpx.Client
    page_window: PageWindow

    def close(self) -> None:
        """Stop background work and release resources. Safe to call more than once.

        Each step runs even when one before it fails (logged): a window that won't close still lets the
        database and connections go."""
        failed = 0
        for name, step in (
            ("sign-in window", self.services.entries.close_sign_in_window),
            ("page window", self.page_window.close),  # before the scheduler, so a lookup waiting on it returns
            ("read retries", http_retry.stop_retries),  # before the scheduler: its lookups stop waiting to retry
            ("scheduler", self.services.scheduler.stop),
            ("auto entries", self.services.auto_entries.stop),  # before the http client its entries go through
            ("licence checks", self.services.licence_checks.stop),  # before the http client its check uses
            ("update download", self.services.installs.stop),  # before the http client it streams through
            ("settings", self.services.settings.close),  # after every step that may still change them: writes them out
            ("http client", self.http.close),
            ("database", self.engine.dispose),
        ):
            try:
                step()
            except Exception:
                failed += 1
                logger.exception("closing the %s failed", name)
        if failed:
            logger.error("resources released, %d step(s) failed", failed)
        else:
            logger.info("resources released")


def build(data_dir: Path, db_file: Path, settings_file: Path) -> Container:
    engine = make_engine(db_file)
    http = httpx.Client()
    try:
        return _wire(engine, http, data_dir, db_file, settings_file)
    except BaseException:  # nothing was handed out to close them later: a failed start lets go of both here
        http.close()
        engine.dispose()
        raise


def _wire(engine: Engine, http: httpx.Client, data_dir: Path, db_file: Path, settings_file: Path) -> Container:
    migrate(engine)
    uow = SqlUnitOfWorkFactory(engine)
    http_retry.resume_retries()  # a container closed earlier in this process left retries stopped
    settings = JsonSettingsRepository(settings_file)
    _follow_language(settings)
    follow_debug_log(settings)
    vault = KeyringVault(backend=native_backend())
    site_client = SiteClient(http)
    source = OfficialSite(site_client)
    window = AppSignInWindow(
        lambda: app_argv(SIGN_IN_FLAG),
        sign_in_window_look,
        data_dir / "tcg_plus_window",
        paths.log_dir() / "sign-in-window.log",
    )
    entries = StoreEntries(TcgPlusAccounts(http), window, vault, uow, utc_now)
    stores = StoreEvents(uow, TcgPlusEvents(site_client), settings, utc_now, entries)
    products = Products(uow, source, settings, utc_now)
    product_files = HttpPictureFiles(data_dir / "product_pictures", http, kind="product picture")
    prize_files = HttpPictureFiles(data_dir / "prize_pictures", http)
    photos = SavedPhotos([product_files, prize_files], http)
    email, telegram = EmailNotifier(vault), TelegramNotifier(vault, http, photos=photos)
    dispatcher = Dispatcher(
        uow,
        [ToastNotifier(), email, telegram],
        settings,
        utc_now,
        fallback_link=source.events_url,
        players=PlayerAlerts(uow, [email, telegram], entries),
        pictures=AlertPictures(uow),
    )
    timed = TimedAlerts(uow, settings, utc_now, also=(stores, products))
    check = CheckSite(uow, source, stores, products, dispatcher, timed, settings, utc_now)
    geocoding = GeocodeVenues(uow, NominatimGeocoder(http), settings, utc_now)
    page_window = PageWindow(
        lambda: app_argv(READ_PAGE_FLAG), data_dir / "page_window", paths.log_dir() / "page-window.log"
    )
    prices = TicketPrices(uow, HttpTicketPages(http, browser=page_window), utc_now)
    pictures = PrizePictures(uow, prize_files)
    product_pictures = ProductPictures(uow, product_files, products)
    licence = build_licence(data_dir, http)
    auto_entries = AutoEntries(uow, entries, dispatcher, utc_now, allowed=lambda: licence.status().licensed)
    rules = AutoEntryRules(uow, entries, auto_entries.arm, auto_entries.rules_due, settings, utc_now)
    auto_entries.follow_rules(rules.apply)
    updates = UpdateChecker(
        GitHubReleases(http, os.environ.get(RELEASES_ENV) or DEFAULT_URL), settings, APP_VERSION, utc_now
    )
    installs = UpdateInstall(
        ZipDownloader(http, TRUSTED_RELEASE_KEYS), WindowsUpdateInstaller(), data_dir / paths.UPDATES, APP_VERSION
    )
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
        utc_now,
        first=(("TCG+ entries", entries.refresh),),
        also=(("product pictures", product_pictures.fill_missing),),
        allowed=lambda: licence.status().licensed,
        updates=updates,
    )
    scheduler.subscribe(auto_entries.rules_due)  # a check may have listed events the rules match
    services = AppServices(
        board=Board(uow, settings, utc_now),
        scheduler=scheduler,
        settings=settings,
        geocoding=geocoding,
        prices=prices,
        pictures=pictures,
        players=Players(uow, utc_now),
        stores=stores,
        store_pages=StoreEventPages(TcgPlusEventDetails(site_client), utc_now),
        products=products,
        product_pictures=product_pictures,
        entries=entries,
        auto_entries=auto_entries,
        auto_entry_rules=rules,
        notification_setup=NotificationSetup(dispatcher, vault, telegram),
        start_at_logon=StartAtLogon(RegistryAutostart(), settings),
        browsers=Browsers(RegistryBrowsers(), settings),
        diagnostics=Diagnostics(
            settings, uow, paths.log_dir(), lambda: run_header.header_lines(data_dir, logging_setup.level_from_env())
        ),
        licence=licence,
        licence_checks=LicenceChecks(licence),
        updates=updates,
        installs=installs,
        data_dir=data_dir,
        log_dir=paths.log_dir(),
        log_level_env=logging_setup.level_from_env(),
    )
    logger.info("services built (database %s)", db_file)
    return Container(services, engine, http, page_window)


def build_licence(data_dir: Path, http: httpx.Client) -> Licence:
    """The licence from clavren.breren.com, kept in the data folder protected for this Windows account."""
    config = LicenceConfig(
        product=LICENCE_PRODUCT,
        app_version=APP_VERSION,
        device_name=os.environ.get("COMPUTERNAME") or platform.node() or "computer",
        platform=f"windows-{MACHINES.get(platform.machine().lower(), platform.machine().lower() or 'unknown')}",
    )
    store = FileLicenceStore.for_windows(data_dir / LICENCE_FILE, LICENCE_PRODUCT)
    return Licence(config, store, HttpLicenceServer(http), Ed25519Crypto(), utc_now)


def _follow_language(settings: JsonSettingsRepository) -> None:
    """Use the saved language (or the system's) now and after every settings change.

    Subscribed before the window, so the language is switched by the time the window rebuilds.
    """
    i18n.configure(system_locale_tag())
    i18n.choose(settings.current.language)
    settings.subscribe(lambda s: i18n.choose(s.language))


def follow_debug_log(settings: SettingsRepository) -> None:
    """Apply the Detailed log switch now (a saved "on" holds from the start) and whenever it changes."""
    logging_setup.apply_level(settings.current.debug_log)
    settings.subscribe(lambda s: logging_setup.apply_level(s.debug_log))
