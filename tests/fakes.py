#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:30.263374
Revised: 2026/10/05 11:14:45.879460

Test doubles for the application ports.
"""

import datetime as dt
from collections.abc import Callable

from bounty_board.application.ports.notify import Message, NotifyError
from bounty_board.application.ports.site import RegionalsPage
from bounty_board.application.ports.tickets import TicketPage, TicketPageError
from bounty_board.domain.events import EventPage, Regional
from bounty_board.domain.preferences import Settings, from_dict, to_dict
from bounty_board.domain.prizes import PrizeGallery, PrizePicture, PrizeTable, PrizeTier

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
        self._listeners: list[Callable[[Settings], None]] = []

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


class FakeNotifier:
    def __init__(self, channel: str = "fake", enabled: bool = True, fail: str | None = None) -> None:
        self.channel = channel
        self.enabled = enabled
        self.fail = fail
        self.sent: list[Message] = []

    def is_enabled(self, settings: Settings) -> bool:
        return self.enabled

    def send(self, message: Message, settings: Settings) -> None:
        if self.fail:
            raise NotifyError(self.fail)
        self.sent.append(message)


class FakeSource:
    def __init__(self) -> None:
        self.pages: list[EventPage] | Exception = []
        self.regionals: dict[str, list[Regional] | Exception] = {}
        self.prizes: dict[str, PrizeTable] = {}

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
        return RegionalsPage(list(found), self.prizes.get(page_url, PRIZES), PICTURES)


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


class FakeGeocoder:
    def __init__(self, places: dict[str, tuple[float, float]] | None = None, error: Exception | None = None) -> None:
        self.places = places or {}
        self.error = error
        self.queries: list[str] = []

    def locate(self, query: str):
        from bounty_board.domain.geo import Coordinates

        self.queries.append(query)
        if self.error:
            raise self.error
        found = self.places.get(query)
        return Coordinates(*found) if found else None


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
