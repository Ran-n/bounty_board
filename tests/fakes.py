#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:30.263374
Revised: 2026/11/21 18:34:26.029761

Test doubles for the application ports.
"""

import datetime as dt
import threading
from collections.abc import Callable, Sequence
from pathlib import Path
from zoneinfo import ZoneInfo

from bounty_board.application.ports.browsers import BrowserLaunchError, InstalledBrowser
from bounty_board.application.ports.notify import Message, NotifyError
from bounty_board.application.ports.pictures import PictureError
from bounty_board.application.ports.site import MissingError, RegionalsPage, SourceError
from bounty_board.application.ports.store_entries import Area, SignedOutError
from bounty_board.application.ports.tickets import TicketPage, TicketPageError
from bounty_board.application.ports.updates import ReleaseFeedError
from bounty_board.domain.events import EventPage, Regional
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.preferences import HomeLocation, Settings, from_dict, to_dict
from bounty_board.domain.pricing import Money
from bounty_board.domain.prizes import PrizeGallery, PrizePicture, PrizeTable, PrizeTier
from bounty_board.domain.products import Product, ProductDetails
from bounty_board.domain.store_entries import Answer, EntryConditions, EntryOutcome, EntryResult, TcgPlusAccount
from bounty_board.domain.store_event_details import EventStatus, LoggedChange, StoreEventDetails
from bounty_board.domain.store_events import StoreEvent, StoreListing
from bounty_board.domain.updates import Release, parse_version

START = dt.datetime(2026, 10, 4, 10, 0, tzinfo=dt.UTC)
"""Where every test clock starts."""
MADRID = ZoneInfo("Europe/Madrid")
HOME = HomeLocation("Vigo, Spain", 42.2406, -8.7207)
NEAR = Coordinates(42.2310, -8.7120)
"""About 1.3 km from ``HOME``."""
TOWN = Coordinates(42.4300, -8.6440)
"""About 22 km from ``HOME`` (Pontevedra)."""
FIVE_EUROS = Money(500, "EUR")
FAR = Coordinates(43.3623, -8.4115)
"""About 127 km from ``HOME`` (A Coruña)."""

EVENTS_URL = "https://example.test/events/"
REG_URL = "https://example.test/events/regional-a.html"
PRIZES: PrizeTable = (
    PrizeTier("Participation", ("Booster Pack x6",)),
    PrizeTier("Champion", ("Promotion Playmat x1", "Champion Card Set x1")),
)
PICTURES: PrizeGallery = (
    PrizePicture("Promotion Playmat", ("https://img.test/playmat.webp",)),
    PrizePicture("Event Pack Vol.9", ("https://img.test/pack.webp", "https://img.test/card1.webp")),
)


class FakeClock:
    def __init__(self, start: dt.datetime) -> None:
        self.now = start

    def __call__(self) -> dt.datetime:
        return self.now

    def advance(self, **kwargs) -> None:
        self.now += dt.timedelta(**kwargs)


class FakeSettings:
    def __init__(self, settings: Settings | None = None) -> None:
        self._settings = settings or Settings(toast_enabled=False)
        self.load_error = ""
        self.closed = False
        self._listeners: list[Callable[[Settings], None]] = []
        self._failure_listeners: list[Callable[[Exception], None]] = []

    @property
    def current(self) -> Settings:
        return self._settings

    def update(self, change: Callable[[Settings], None]) -> Settings:
        updated = from_dict(to_dict(self._settings))
        change(updated)
        self._settings = updated
        for listener in self._listeners:
            listener(updated)
        return updated

    def subscribe(self, listener: Callable[[Settings], None]) -> None:
        self._listeners.append(listener)

    def subscribe_write_failed(self, listener: Callable[[Exception], None]) -> None:
        self._failure_listeners.append(listener)

    def fail_write(self, ex: Exception) -> None:
        """Pretend the file write of the latest change failed (what the real writer reports on its thread)."""
        for listener in self._failure_listeners:
            listener(ex)

    def close(self) -> None:
        self.closed = True


class FakeNotifier:
    def __init__(
        self, channel: str = "fake", enabled: bool = True, fail: str | None = None, per_alert: bool = False
    ) -> None:
        self.channel = channel
        self.per_alert = per_alert
        self.enabled = enabled
        self.fail = fail
        self.sent: list[Message] = []
        self.sent_to: list[tuple[str, Message]] = []
        """Messages sent to a player's own address."""
        self.main = ""
        """Where this channel sends every alert (``main_address``)."""

    def is_enabled(self, settings: Settings) -> bool:
        return self.enabled

    def send(self, message: Message, settings: Settings) -> None:
        if self.fail:
            raise NotifyError(self.fail)
        self.sent.append(message)

    def send_to(self, address: str, message: Message, settings: Settings) -> None:
        if self.fail:
            raise NotifyError(self.fail)
        self.sent_to.append((address, message))

    def main_address(self, settings: Settings) -> str:
        return self.main if self.enabled else ""


class FakeSource:
    def __init__(self) -> None:
        self.pages: list[EventPage] | Exception = []
        self.regionals: dict[str, list[Regional] | Exception] = {}
        self.prizes: dict[str, PrizeTable] = {}
        self.locations: dict[str, list[str] | Exception] = {}
        self.missed: dict[str, int] = {}
        self.located: list[str] = []
        """Pages whose location was asked for, in order."""

    @property
    def events_url(self) -> str:
        return EVENTS_URL

    def fetch_event_pages(self) -> list[EventPage]:
        if isinstance(self.pages, Exception):
            raise self.pages
        return list(self.pages)

    def tournament_pages(self, pages: list[EventPage]) -> list[str]:
        return sorted(p.url for p in pages if "regional" in p.url or "treasure" in p.url)

    def fetch_regionals(self, page_url: str) -> RegionalsPage:
        found = self.regionals.get(page_url, [])
        if isinstance(found, Exception):
            raise found
        return RegionalsPage(list(found), self.prizes.get(page_url, PRIZES), PICTURES, self.missed.get(page_url, 0))

    def fetch_locations(self, page_url: str) -> list[str]:
        self.located.append(page_url)
        found = self.locations.get(page_url, [])
        if isinstance(found, Exception):
            raise found
        return list(found)


class FakeStoreSource:
    """TCG+ search results; ``result`` may be an exception to raise. Searches are recorded."""

    def __init__(self) -> None:
        self.result: StoreListing | Exception = StoreListing()
        self.searches: list[tuple[Coordinates, int, dt.date, dt.date]] = []

    def search(self, centre: Coordinates, radius_km: int, first_day: dt.date, last_day: dt.date) -> StoreListing:
        self.searches.append((centre, radius_km, first_day, last_day))
        if isinstance(self.result, Exception):
            raise self.result
        return self.result

    def returns(self, *events: StoreEvent, complete: bool = True) -> None:
        self.result = StoreListing(list(events), complete)


class FakeStoreEventDetails:
    """Event pages by TCG+ ID; a missing ID, or one mapped to an exception, raises like an unreadable page.
    Reads are recorded."""

    def __init__(self) -> None:
        self.pages: dict[int, StoreEventDetails | Exception] = {}
        self.reads: list[int] = []

    def details(self, event_id: int) -> StoreEventDetails:
        self.reads.append(event_id)
        page = self.pages.get(event_id, MissingError(f"TCG+ event {event_id}: HTTP 404"))
        if isinstance(page, Exception):
            raise page
        return page


class FakeProductSource:
    """The product list; ``result`` may be an exception to raise. Reads are counted."""

    def __init__(self) -> None:
        self.result: list[Product] | Exception = []
        self.reads = 0
        self.details: dict[str, ProductDetails | Exception] = {}
        self.pages_read: list[str] = []

    def fetch_products(self) -> list[Product]:
        self.reads += 1
        if isinstance(self.result, Exception):
            raise self.result
        return list(self.result)

    def fetch_details(self, link: str) -> ProductDetails:
        self.pages_read.append(link)
        found = self.details.get(link, ProductDetails())
        if isinstance(found, Exception):
            raise found
        return found


class FakeTicketPages:
    """Ticket page text per URL; a missing URL raises ``TicketPageError`` like an unreachable page."""

    def __init__(self, pages: dict[str, str] | None = None, currency: str = "") -> None:
        self.pages = pages or {}
        self.currency = currency
        self.reads: list[str] = []

    def read(self, url: str) -> TicketPage:
        self.reads.append(url)
        if url not in self.pages:
            raise TicketPageError(f"{url}: unreachable")
        return TicketPage(self.pages[url], self.currency)


class FakePictureFiles:
    """Saved pictures in memory; URLs in ``broken`` fail to download like an unreachable image."""

    def __init__(self, broken: set[str] | None = None) -> None:
        self.saved: dict[str, bytes] = {}
        self.broken = broken or set()
        self.downloads: list[str] = []

    def has(self, url: str) -> bool:
        return url in self.saved

    def download(self, url: str) -> None:
        self.downloads.append(url)
        if url in self.broken:
            raise PictureError(f"{url}: unreachable")
        self.saved[url] = b"image:" + url.encode()

    def local_path(self, url: str) -> str | None:
        return f"C:/saved/{abs(hash(url))}.webp" if url in self.saved else None


class FakeVault:
    def __init__(self) -> None:
        self.values: dict[str, str] = {}

    def get(self, name: str) -> str:
        return self.values.get(name, "")

    def set(self, name: str, value: str) -> None:
        if value:
            self.values[name] = value
        else:
            self.values.pop(name, None)


class FakeTcgPlusApi:
    """TCG+ with two accounts, one per token. ``valid`` tokens are accepted; ``renewals`` maps an expired
    token to its renewal; ``entries`` holds each account's entered events, by account ID."""

    def __init__(self) -> None:
        self.accounts = {"token-1": TcgPlusAccount("Ran", "bnid-1"), "token-2": TcgPlusAccount("Ana", "bnid-2")}
        self.valid = set(self.accounts)
        self.renewals: dict[str, str] = {}
        self.conditions_for: dict[int, EntryConditions] = {}
        self.answer = EntryResult(EntryOutcome.REGISTERED)
        self.cancel_answer = EntryResult(EntryOutcome.CANCELLED)
        self.entries: dict[str, set[int]] = {}
        self.down: SourceError | None = None
        self.calls: list[tuple[str, str, int]] = []
        """(action, account name, event ID)."""
        self.answers_for: dict[int, tuple[Answer, ...]] = {}
        """The answers sent with each event's latest register."""
        self.answers: list[EntryResult] = []
        """Answers to the next registers, one per call, before ``answer`` (which answers once these run out)."""
        self.clock: tuple[dt.datetime, dt.datetime] | None = None
        """What ``server_clock`` gives."""
        self.reads: list[tuple[str, str, int]] = []
        """(read, account name, event ID; 0 for the entry list): the conditions and entry-list calls."""

    def renew(self, token: str) -> str:
        self._reachable()
        if token not in self.renewals:
            raise SignedOutError("expired")
        fresh = self.renewals.pop(token)
        self.accounts[fresh] = self.accounts[token]
        self.valid.add(fresh)
        return fresh

    def account(self, token: str) -> TcgPlusAccount:
        return self._check(token)

    def conditions(self, token: str, event_id: int) -> EntryConditions:
        self.reads.append(("conditions", self._check(token).player_name, event_id))
        return self.conditions_for.get(event_id, EntryConditions())

    def register(self, token: str, event_id: int, answers: Sequence[Answer] = ()) -> EntryResult:
        account = self._check(token)
        self.calls.append(("register", account.player_name, event_id))
        self.answers_for[event_id] = tuple(answers)
        answer = self.answers.pop(0) if self.answers else self.answer
        if answer.outcome.entered:
            self.entries.setdefault(account.account_id, set()).add(event_id)
        return answer

    def cancel(self, token: str, event_id: int) -> EntryResult:
        account = self._check(token)
        self.calls.append(("cancel", account.player_name, event_id))
        if self.cancel_answer.outcome is EntryOutcome.CANCELLED:
            self.entries.get(account.account_id, set()).discard(event_id)
        return self.cancel_answer

    def entered(self, token: str) -> set[int]:
        account = self._check(token)
        self.reads.append(("entered", account.player_name, 0))
        return set(self.entries.get(account.account_id, set()))

    def server_clock(self) -> tuple[dt.datetime, dt.datetime] | None:
        return self.clock

    def _reachable(self) -> None:
        if self.down is not None:
            raise self.down

    def _check(self, token: str) -> TcgPlusAccount:
        self._reachable()
        if token not in self.valid:
            raise SignedOutError("token turned down")
        return self.accounts[token]


class FakeSignInWindow:
    """The TCG+ window: ``capture`` returns ``token`` (``None`` = closed first) or raises ``error``; ``visit``
    records the page, runs ``on_visit`` (what the user does there) and returns ``held`` (else the token it got)."""

    def __init__(self) -> None:
        self.token: str | None = "token-1"
        self.error: Exception | None = None
        self.opened: list[Area | None] = []
        """Where each window opened over."""
        self.closed = 0
        self.hold: threading.Event | None = None
        """When set, the window stays "open" until this event is set."""
        self.visits: list[tuple[str, str]] = []
        """(token, URL) of each visit."""
        self.on_visit: Callable[[], None] | None = None
        self.held: str | None = None

    def capture(self, over: Area | None = None) -> str | None:
        self.opened.append(over)
        if self.hold is not None:
            self.hold.wait(5)
        if self.error is not None:
            raise self.error
        return self.token

    def visit(self, token: str, url: str, over: Area | None = None) -> str | None:
        self.opened.append(over)
        self.visits.append((token, url))
        if self.hold is not None:
            self.hold.wait(5)
        if self.error is not None:
            raise self.error
        if self.on_visit is not None:
            self.on_visit()
        return self.held or token

    def close(self) -> None:
        self.closed += 1


class FakeGeocoder:
    """``places`` maps a query to (latitude, longitude) or (latitude, longitude, country code)."""

    def __init__(self, places: dict[str, tuple] | None = None, error: Exception | None = None) -> None:
        self.places = places or {}
        self.error = error
        self.queries: list[str] = []

    def locate(self, query: str):
        from bounty_board.domain.geo import Coordinates, Place

        self.queries.append(query)
        if self.error:
            raise self.error
        found = self.places.get(query)
        return Place(Coordinates(found[0], found[1]), *found[2:]) if found else None


class FakeChatFinder:
    def __init__(self, chat_id: str = "", error: Exception | None = None) -> None:
        self.chat_id = chat_id
        self.error = error

    def find_chat_id(self) -> str:
        if self.error:
            raise self.error
        return self.chat_id


class FakeAutostart:
    def __init__(self, enabled: bool = False) -> None:
        self.enabled = enabled
        self.calls: list[str] = []

    def is_enabled(self) -> bool:
        return self.enabled

    def enable(self) -> None:
        self.calls.append("enable")
        self.enabled = True

    def disable(self) -> None:
        self.calls.append("disable")
        self.enabled = False


class FakeBrowserCatalog:
    """Installed browsers kept in a list; launches are recorded, or fail with ``error``."""

    def __init__(self, browsers: list[InstalledBrowser] | None = None) -> None:
        self.browsers = browsers or []
        self.launched: list[tuple[str, str]] = []
        self.error: BrowserLaunchError | None = None

    def installed(self) -> list[InstalledBrowser]:
        return list(self.browsers)

    def launch(self, browser: InstalledBrowser, url: str) -> None:
        if self.error:
            raise self.error
        self.launched.append((browser.key, url))


RELEASE_PAGE = "https://example.test/releases/v{version}"
RELEASE_FILES = "https://example.test/download/v{version}/bounty-board-{version}-windows.zip"


def release(version: str = "99.0.0", installable: bool = True, signed: bool = True) -> Release:
    """A published release; ``installable`` gives it the Windows zip, its ``.b3`` and (unless ``signed`` is off) its
    ``.sig``."""
    zip_url = RELEASE_FILES.format(version=version)
    return Release(
        parse_version(version),
        RELEASE_PAGE.format(version=version),
        zip_url if installable else None,
        zip_url + ".b3" if installable else None,
        zip_url + ".sig" if installable and signed else None,
    )


class FakeReleaseFeed:
    """Answers ``result`` (a release, or a ``ReleaseFeedError`` to raise) and counts the calls."""

    def __init__(self, result: Release | ReleaseFeedError | None = None) -> None:
        self.result: Release | ReleaseFeedError = result if result is not None else release()
        self.calls = 0

    def latest(self) -> Release:
        self.calls += 1
        if isinstance(self.result, ReleaseFeedError):
            raise self.result
        return self.result


class FakeUpdateDownloader:
    """Unpacks a release into ``<target>/app`` with a ``bounty-board.exe`` in it, reporting ``steps`` of progress
    out of ``total``; or raises ``error``. ``hold`` (when set) keeps it waiting until released."""

    def __init__(self, total: int | None = 1000, steps: Sequence[int] = (0, 250, 500, 1000)) -> None:
        self.total = total
        self.steps = tuple(steps)
        self.error: Exception | None = None
        self.hold: threading.Event | None = None
        self.calls: list[tuple[str, Path]] = []

    def download(self, release: Release, target_dir: Path, progress, stop: threading.Event) -> Path:
        self.calls.append((str(release.version), target_dir))
        for done in self.steps:
            progress(done, self.total)
            if self.hold is not None:
                self.hold.wait(10)
        if self.error is not None:
            raise self.error
        folder = target_dir / "app"
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "bounty-board.exe").write_bytes(b"MZ new")
        return folder


class FakeUpdateInstaller:
    """The packaged app's folder (``None`` = run from source); records the helper's start, or fails it."""

    def __init__(self, app: Path | None, writable: bool = True) -> None:
        self.app = app
        self.writable = writable
        self.started: list[tuple[Path, Path, str]] = []
        self.error: Exception | None = None
        self.left: Path | None = None
        self.order: list[str] = []

    def app_folder(self) -> Path | None:
        return self.app

    def can_write(self, folder: Path) -> bool:
        return self.writable

    def leftover(self) -> Path | None:
        return self.left if self.left is not None and self.left.exists() else None

    def start(self, prepared: Path, target: Path, old_version: str) -> None:
        self.order.append("helper")
        if self.error is not None:
            raise self.error
        self.started.append((prepared, target, old_version))


def page(url: str = REG_URL, title: str = "Regionals A", kind: str = "Tournament", period: str = "2026") -> EventPage:
    return EventPage(url=url, title=title, kind=kind, period=period)


def regional(
    organizer: str = "Victory Road",
    date_text: str = "November 28-29, 2026",
    venue: str = "IFA, Elx, Spain",
    region: str = "Europe",
    page_url: str = REG_URL,
    link: str = "https://reg.test/1",
    note: str = "",
) -> Regional:
    return Regional(
        page_url=page_url,
        region=region,
        organizer=organizer,
        date_text=date_text,
        venue=venue,
        link=link,
        registration_note=note,
    )


def store_event(
    event_id: int = 101,
    store_id: int = 7,
    store_name: str = "Dragon Cards",
    starts_at: dt.datetime = dt.datetime(2026, 10, 10, 17, 0, tzinfo=MADRID),
    where: Coordinates | None = NEAR,
    fee: Money | None = FIVE_EUROS,
    capacity: int | None = 16,
    lottery: bool = False,
    opens_at: dt.datetime | None = None,
    cancelled: bool = False,
    listed_at: dt.datetime | None = None,
    series: str = "[October 2026] OP Store Tournament Event",
) -> StoreEvent:
    return StoreEvent(
        id=event_id,
        store_id=store_id,
        store_name=store_name,
        series=series,
        starts_at=starts_at,
        address="Rúa do Príncipe 1, 36202 Vigo",
        coordinates=where,
        entry_fee=fee,
        capacity=capacity,
        lottery=lottery,
        registration_opens_at=opens_at,
        cancelled=cancelled,
        store_link="https://dragon.test",
        listed_at=listed_at,
    )


def store_event_details(
    event_id: int = 101,
    applicants: int = 5,
    capacity: int | None = 16,
    full: bool = False,
    lottery: bool = False,
    status: EventStatus = EventStatus.ACCEPTING,
    changes: tuple[LoggedChange, ...] = (),
    banner_url: str = "",
    **more: object,
) -> StoreEventDetails:
    values: dict[str, object] = dict(
        event_id=event_id,
        status=status,
        applicants=applicants,
        capacity=capacity,
        full=full,
        lottery=lottery,
        registration_opens_at=dt.datetime(2026, 9, 1, 17, tzinfo=dt.UTC),
        registration_closes_at=None,
        formats=("Constructed : Standard Regulation",),
        team_size=1,
        conditions="Themed Battle: Four Emperors leaders only",
        notes="Doors open 30 minutes early",
        description="For more information, see the official website.",
        phone="986 000 000",
        banner_url=banner_url,
        identity_check=False,
        at_store_only=False,
        changes=changes,
    )
    return StoreEventDetails(**(values | more))  # type: ignore[arg-type]


def product(
    link: str = "https://example.test/products/op18.html",
    title: str = "BOOSTER PACK -THE DOMINANCE OF GOD- [OP-18]",
    category: str = "boosters",
    release_date: dt.date | None = dt.date(2026, 11, 20),
    price: str = "USD $4.99 per pack",
    tags: tuple[str, ...] = (),
    listed_on: dt.date | None = None,
) -> Product:
    return Product(
        link=link,
        title=title,
        category=category,
        release_date=release_date,
        price=price,
        image="https://example.test/img/op18.webp",
        tags=tags,
        listed_on=listed_on,
    )
