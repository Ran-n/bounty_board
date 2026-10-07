#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:30.117051
Revised: 2026/10/06 11:06:28.127732

Real Flet control trees built against a fake Page, with real use cases on a
real SQLite database underneath.
"""

from types import SimpleNamespace
from unittest.mock import MagicMock

import flet as ft
import pytest

from bounty_board.application.notification_setup import NotificationSetup
from bounty_board.application.players import Players
from bounty_board.application.services import AppServices
from bounty_board.application.startup import StartAtLogon
from tests.fakes import REG_URL, FakeAutostart, FakeChatFinder, FakeVault, page, regional


@pytest.fixture
def fake_page():
    return SimpleNamespace(
        update=MagicMock(),
        show_dialog=MagicMock(),
        pop_dialog=MagicMock(),
        run_task=MagicMock(),
        launch_url=MagicMock(),
        platform_brightness=ft.Brightness.DARK,
    )


@pytest.fixture
def services(wired, settings, tmp_path, uow, clock):
    return AppServices(
        board=wired.board,
        scheduler=wired.scheduler,
        settings=settings,
        geocoding=wired.geocoding,
        prices=wired.prices,
        pictures=wired.pictures,
        players=Players(uow, clock),
        stores=wired.stores,
        notification_setup=NotificationSetup(wired.dispatcher, FakeVault(), FakeChatFinder("5"), settings),
        start_at_logon=StartAtLogon(FakeAutostart(), settings),
        data_dir=tmp_path,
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


def walk(control):
    """Every control in a tree, depth first."""
    yield control
    for name in ("content", "controls", "destinations"):
        child = getattr(control, name, None)
        if isinstance(child, list):
            for c in child:
                yield from walk(c)
        elif isinstance(child, ft.BaseControl):
            yield from walk(child)


def texts(control) -> list[str]:
    return [c.value for c in walk(control) if isinstance(c, ft.Text) and c.value]
