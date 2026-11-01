#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:30.117051
Revised: 2026/11/01 17:05:23.106614

Real Flet control trees built against a fake Page, with real use cases on a
real SQLite database underneath.
"""

import json
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import MagicMock

import flet as ft
import pytest

from bounty_board import i18n
from bounty_board.application.browsers import Browsers
from bounty_board.application.diagnostics import Diagnostics
from bounty_board.application.notification_setup import NotificationSetup
from bounty_board.application.players import Players
from bounty_board.application.services import AppServices
from bounty_board.application.startup import StartAtLogon
from bounty_board.ui import background
from tests.fakes import REG_URL, FakeAutostart, FakeBrowserCatalog, FakeChatFinder, FakeVault, page, regional


@pytest.fixture
def fake_page():
    return SimpleNamespace(
        update=MagicMock(),
        show_dialog=MagicMock(),
        pop_dialog=MagicMock(),
        run_task=MagicMock(),
        launch_url=MagicMock(),
        platform_brightness=ft.Brightness.DARK,
        window=SimpleNamespace(left=100.0, top=50.0, width=1200.0, height=900.0),
    )


@pytest.fixture(autouse=True)
def inline_workers(monkeypatch):
    """Work handed off the UI thread runs where it is asked, and its outcome is shown at once."""
    monkeypatch.setattr(background, "_start", lambda name, target: target())
    monkeypatch.setattr(background, "_deliver", lambda page, name, show: show())


@pytest.fixture
def browser_catalog():
    return FakeBrowserCatalog()


@pytest.fixture
def services(wired, settings, tmp_path, uow, clock, browser_catalog):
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
        notification_setup=NotificationSetup(wired.dispatcher, FakeVault(), FakeChatFinder("5")),
        start_at_logon=StartAtLogon(FakeAutostart(), settings),
        browsers=Browsers(browser_catalog, settings),
        diagnostics=Diagnostics(settings, uow, tmp_path / "logs", lambda: ["==== Bounty Board test started ===="]),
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
