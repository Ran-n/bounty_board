#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 12:51:49.405872
Revised: 2026/10/19 12:51:49.405872

Contract test against the real Bandai TCG+: the event pages of a few real
store events read in full, without an account.

Deselected by default (it needs the network); run it with
``uv run pytest -m live`` before a release and whenever TCG+ looks different.
"""

import datetime as dt

import httpx
import pytest

from bounty_board.adapters.official_site.client import SiteClient
from bounty_board.adapters.tcg_plus.details import TcgPlusEventDetails
from bounty_board.adapters.tcg_plus.source import TcgPlusEvents
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.store_event_details import EventStatus

pytestmark = pytest.mark.live

MADRID = Coordinates(40.4168, -3.7038)
"""A city with plenty of store events at any time."""


@pytest.fixture(scope="module")
def client():
    with httpx.Client() as http:
        yield SiteClient(http)


@pytest.fixture(scope="module")
def events(client):
    today = dt.date.today()
    found = TcgPlusEvents(client).search(MADRID, 50, today, today + dt.timedelta(days=30)).events
    assert found, "no store events around Madrid in the next 30 days"
    return found[:5]


def test_real_event_pages_read_in_full(client, events):
    pages = TcgPlusEventDetails(client)
    for event in events:
        d = pages.details(event.id)
        assert d.event_id == event.id
        assert d.status is not EventStatus.UNKNOWN
        assert d.applicants >= 0
        assert d.formats, f"event {event.id} has no named format"
        assert d.description
