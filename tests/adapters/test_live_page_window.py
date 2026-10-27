#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 14:16:19.734889
Revised: 2026/10/27 14:16:19.734889

Contract test against real Tixr: a Tixr Regional the official site links to
still turns plain HTTP away with DataDome, and the hidden page window, in a
real copy of the app with a real WebView2 engine, still gets through to the
event page.

Deselected by default (it needs the network and WebView2); run it with
``uv run pytest -m live``. Skipped while the site links no Tixr Regional.
"""

import logging

import httpx
import pytest

from bounty_board.adapters.official_site.client import SiteClient
from bounty_board.adapters.official_site.source import OfficialSite
from bounty_board.adapters.page_window import READ_PAGE_FLAG, PageWindow
from bounty_board.adapters.ticket_pages import HttpTicketPages, offer_lines
from bounty_board.adapters.windows.self_launch import app_argv

pytestmark = pytest.mark.live


@pytest.fixture(scope="module")
def tixr_url():
    with httpx.Client() as client:
        site = OfficialSite(SiteClient(client))
        for url in site.tournament_pages(site.fetch_event_pages()):
            for r in site.fetch_regionals(url).regionals:
                if "tixr.com/" in r.link:
                    return r.link
    pytest.skip("the official site links no Tixr Regional right now")


@pytest.fixture
def window(tmp_path):
    reader = PageWindow(lambda: app_argv(READ_PAGE_FLAG), tmp_path / "profile", tmp_path / "page-window.log")
    yield reader
    reader.close()


def test_tixr_still_refuses_plain_http_and_the_page_window_gets_through(tixr_url, window, caplog):
    caplog.set_level(logging.INFO)
    with httpx.Client() as client:
        page = HttpTicketPages(client, browser=window).read(tixr_url)
    messages = [r.getMessage() for r in caplog.records if r.name.startswith("bounty_board.adapters")]
    assert any("DataDome bot wall" in m for m in messages), messages
    assert any(m.startswith(f"read {tixr_url} in the page window") for m in messages), messages
    assert "Tixr" in page.text and "captcha" not in page.text.lower()


def test_the_page_window_returns_the_event_data(tixr_url, window):
    html = window.read(tixr_url)
    assert '"@type": "Event"' in html or '"@type":"Event"' in html
    assert isinstance(offer_lines(html), list)  # offers may be empty while Tixr lists no tickets
