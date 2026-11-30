#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:30.117051
Revised: 2026/11/21 19:17:22.867401

Real Flet control trees built against a fake Page, with real use cases on a
real SQLite database underneath.
"""

import asyncio
import json
import os
import sys
import threading
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import AsyncMock, MagicMock

import flet as ft
import pytest

from bounty_board import i18n
from bounty_board.adapters.sqlite.unit_of_work import SqlUnitOfWorkFactory
from bounty_board.application.auto_entries import AutoEntries
from bounty_board.application.auto_entry_rules import AutoEntryRules
from bounty_board.application.browsers import Browsers
from bounty_board.application.diagnostics import Diagnostics
from bounty_board.application.licence import LicenceChecks
from bounty_board.application.notification_setup import NotificationSetup
from bounty_board.application.players import Players
from bounty_board.application.services import AppServices
from bounty_board.application.startup import StartAtLogon
from bounty_board.application.updates import UpdateChecker, UpdateInstall
from bounty_board.ui import background
from bounty_board.ui.loader import LOAD_THREAD
from tests.fakes import (
    REG_URL,
    FakeAutostart,
    FakeBrowserCatalog,
    FakeChatFinder,
    FakeReleaseFeed,
    FakeUpdateDownloader,
    FakeUpdateInstaller,
    FakeVault,
    page,
    regional,
)
from tests.licence_fakes import licensed


def run_now(task) -> None:
    """Run a page task to its end, as the window's loop would. Each one runs on a helper thread of its own, since a
    task may hand over another (a copy, a link) and asyncio cannot nest. An error the task raised is raised here."""
    errors: list[BaseException] = []

    def go() -> None:
        try:
            asyncio.run(task())
        except BaseException as ex:  # handed back to the caller, which is what a failing run_task would do
            errors.append(ex)

    thread = threading.Thread(target=go, name="page-task", daemon=True)
    thread.start()
    thread.join()
    if errors:
        raise errors[0]


@pytest.fixture
def fake_page():
    return SimpleNamespace(
        update=MagicMock(),
        show_dialog=MagicMock(),
        pop_dialog=MagicMock(),
        run_task=MagicMock(),
        launch_url=AsyncMock(),
        platform_brightness=ft.Brightness.DARK,
        window=SimpleNamespace(left=100.0, top=50.0, width=1200.0, height=900.0),
    )


OFF_LOOP = threading.local()
"""``on`` is set while work that a worker would run is run where the test is (see ``run_off_loop``)."""
UI_SOURCE = os.path.normcase(str(Path(__file__).resolve().parents[2] / "src" / "bounty_board" / "ui")) + os.sep


def run_off_loop(work):
    """Run ``work`` as a worker thread would, on this thread: database reads are then allowed (they are not the
    event loop's), and the loop guard below knows it."""
    previous = getattr(OFF_LOOP, "on", False)
    OFF_LOOP.on = True
    try:
        return work()
    finally:
        OFF_LOOP.on = previous


def assert_not_on_loop(what: str) -> None:
    """Fail when ``what`` (a database read or write) runs on the event loop on behalf of a UI module: on the main
    thread outside a worker, with a module under ``src/bounty_board/ui`` on the stack. Test code may use the
    database freely, as may the application layer on a worker."""
    if getattr(OFF_LOOP, "on", False) or threading.current_thread() is not threading.main_thread():
        return
    frame = sys._getframe(1)
    while frame is not None:
        if os.path.normcase(frame.f_code.co_filename).startswith(UI_SOURCE):
            raise AssertionError(f"{what} on the event loop, from {frame.f_code.co_filename}:{frame.f_lineno}")
        frame = frame.f_back


class GuardedUnitOfWork:
    """The unit-of-work factory, refusing to open one for the UI on the event loop (the owner's rule: the UI never
    waits on the database)."""

    def __init__(self, inner: SqlUnitOfWorkFactory) -> None:
        self._inner = inner

    def __call__(self):
        assert_not_on_loop("a database unit of work was opened")
        return self._inner()


@pytest.fixture
def uow(engine):
    """Every view's database access is guarded: a read or write from the event loop fails the test."""
    return GuardedUnitOfWork(SqlUnitOfWorkFactory(engine))


@pytest.fixture(autouse=True)
def inline_workers(monkeypatch):
    """Work handed off the UI thread runs where it is asked, and its outcome is shown at once."""
    monkeypatch.setattr(background, "_start", lambda name, target: run_off_loop(target))
    monkeypatch.setattr(background, "_deliver", lambda page, name, show: show())


REAL_START, REAL_DELIVER = background._start, background._deliver
"""The helper's own thread start and hand-over, before the autouse fixture swaps in inline ones."""


@pytest.fixture
def real_delivery(monkeypatch, fake_page):
    """Outcomes go through the page's ``run_task`` again (work itself still runs inline)."""
    monkeypatch.setattr(background, "_deliver", REAL_DELIVER)
    fake_page.run_task.side_effect = run_now


@pytest.fixture
def real_threads(monkeypatch, fake_page):
    """Background work on real named threads again (for tests that join them or count them). A view's own reads
    still run where asked: they are quick, and the view is filled as soon as it is shown."""
    monkeypatch.setattr(
        background,
        "_start",
        lambda name, target: run_off_loop(target) if name == LOAD_THREAD else REAL_START(name, target),
    )
    monkeypatch.setattr(background, "_deliver", REAL_DELIVER)
    fake_page.run_task.side_effect = run_now


@pytest.fixture
def window_threads(monkeypatch, fake_page):
    """Only the work that waits for a TCG+ window runs on a real thread (the test releases it); the rest runs
    where it is asked. Outcomes go through the page's ``run_task``."""
    monkeypatch.setattr(background, "_deliver", REAL_DELIVER)
    fake_page.run_task.side_effect = run_now
    monkeypatch.setattr(
        background,
        "_start",
        lambda name, target: REAL_START(name, target) if "window" in name else run_off_loop(target),
    )


def _held(monkeypatch, holds):
    """Work whose ``holds(name)`` is true waits in a queue for the test to run it (``queue.run()`` finishes
    everything started); the rest runs where it is asked, as ``inline_workers`` does."""

    class Held(list):
        def run(self) -> None:
            while self:
                run_off_loop(self.pop(0)[1])

    queue = Held()
    monkeypatch.setattr(
        background,
        "_start",
        lambda name, target: queue.append((name, target)) if holds(name) else run_off_loop(target),
    )
    return queue


@pytest.fixture
def held_work(monkeypatch):
    """Background work other than a view's own reads (a TCG+ request, a details read, a save) waits for the test;
    the reads a view makes run where asked, so its list is filled as soon as it is shown."""
    return _held(monkeypatch, lambda name: name != LOAD_THREAD)


@pytest.fixture
def held_loads(monkeypatch):
    """A view's own reads wait for the test, the rest runs where asked (for the loader's own tests)."""
    return _held(monkeypatch, lambda name: name == LOAD_THREAD)


@pytest.fixture
def browser_catalog():
    return FakeBrowserCatalog()


@pytest.fixture
def licence(clock):
    return licensed(clock)


@pytest.fixture
def release_feed():
    return FakeReleaseFeed()


@pytest.fixture
def updates(release_feed, settings, clock):
    """The new-version check, running 0.16.1 against a feed that offers 99.0.0 until a test says otherwise."""
    return UpdateChecker(release_feed, settings, "0.16.1", clock)


@pytest.fixture
def downloader():
    return FakeUpdateDownloader()


@pytest.fixture
def installer():
    """Run from source unless a test gives it an app folder (``installer.app = ...``)."""
    return FakeUpdateInstaller(None)


@pytest.fixture
def installs(downloader, installer, tmp_path):
    return UpdateInstall(downloader, installer, tmp_path / "updates", "0.16.1")


@pytest.fixture
def services(wired, settings, tmp_path, uow, clock, browser_catalog, licence, updates, installs):
    auto = AutoEntries(uow, wired.entries, wired.dispatcher, clock)
    return AppServices(
        board=wired.board,
        scheduler=wired.scheduler,
        settings=settings,
        geocoding=wired.geocoding,
        prices=wired.prices,
        pictures=wired.pictures,
        players=Players(uow, clock),
        stores=wired.stores,
        store_pages=wired.store_pages,
        products=wired.products,
        product_pictures=wired.product_pictures,
        entries=wired.entries,
        auto_entries=auto,
        auto_entry_rules=AutoEntryRules(uow, wired.entries, auto.arm, auto.rules_due, settings, clock),
        notification_setup=NotificationSetup(wired.dispatcher, FakeVault(), FakeChatFinder("5")),
        start_at_logon=StartAtLogon(FakeAutostart(), settings),
        browsers=Browsers(browser_catalog, settings),
        diagnostics=Diagnostics(settings, uow, tmp_path / "logs", lambda: ["==== Bounty Board test started ===="]),
        licence=licence,
        licence_checks=LicenceChecks(licence),
        updates=updates,
        installs=installs,
        data_dir=tmp_path,
        log_dir=tmp_path / "logs",
        log_level_env=None,
    )


@pytest.fixture
def seeded(wired):
    wired.source.pages = [page(), page("https://example.test/events/fest.html", title="Fest London")]
    wired.source.regionals = {
        REG_URL: [
            regional(organizer="Soon", date_text="October 10, 2026", venue="Porto, Portugal"),
            regional(organizer="Later", date_text="November 7-8, 2026", venue="Bordeaux, France"),
            regional(organizer="Far", region="Oceania", date_text="October 20, 2026", venue="Sydney, Australia"),
        ]
    }
    wired.check.run()
    return wired


class SavePicker:
    """Stands in for ``ft.FilePicker`` and its Windows save dialog: answers ``answer`` and records what was asked."""

    answer: str | None = None
    asked: list[dict] = []

    async def save_file(self, **options):
        SavePicker.asked.append(options)
        return SavePicker.answer


def walk(control):
    """Every control in a tree, depth first."""
    yield control
    for name in ("content", "controls", "destinations", "suffix_icon"):
        child = getattr(control, name, None)
        if isinstance(child, list):
            for c in child:
                yield from walk(c)
        elif isinstance(child, ft.BaseControl):
            yield from walk(child)


def texts(control) -> list[str]:
    return [c.value for c in walk(control) if isinstance(c, ft.Text) and c.value]


def zoom_map(view, zoom: float, latitude: float = 40.0, longitude: float = -3.0) -> None:
    """Report a camera zoom (and where it is centred) to the Map tab, as the window does while the user zooms."""
    centre = SimpleNamespace(latitude=latitude, longitude=longitude)
    view._on_move(SimpleNamespace(camera=SimpleNamespace(zoom=zoom, center=centre)))


LOCALES = Path(i18n.__file__).parent / "locales"
SEGOE_UI = Path("C:/Windows/Fonts/segoeui.ttf")
"""Flutter's text font on Windows; Japanese falls back to Yu Gothic."""
YU_GOTHIC = Path("C:/Windows/Fonts/YuGothM.ttc")
needs_windows_fonts = pytest.mark.skipif(
    not (SEGOE_UI.exists() and YU_GOTHIC.exists()), reason="needs the Windows fonts"
)


def catalog(language: str) -> dict:
    """A language's text catalog, as shipped."""
    return json.loads((LOCALES / f"{language}.json").read_text(encoding="utf-8"))


def text_width(language: str, text: str, size: float) -> float:
    """How wide the window draws ``text`` at ``size`` in ``language``'s font, in logical pixels."""
    from PIL import ImageFont

    return ImageFont.truetype(str(YU_GOTHIC if language == "ja" else SEGOE_UI), size).getlength(text)
