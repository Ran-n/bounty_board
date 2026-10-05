#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.573449
Revised: 2026/10/05 11:14:48.997028

Entry prices: automatic lookups after a check, typed prices, and what wins.
"""

import threading

import pytest

from bounty_board.application.ticket_prices import InvalidPrice
from bounty_board.domain.pricing import Money
from tests.fakes import REG_URL, page, regional


def seed(wired, *regionals):
    wired.source.pages = [page()]
    wired.source.regionals = {REG_URL: list(regionals)}
    wired.check.run()
    return {v.regional.link: v.id for v in wired.board.regionals()}


def prices(wired):
    return {v.regional.link: v.price for v in wired.board.regionals()}


def test_refresh_reads_each_upcoming_ticket_page(wired, clock):
    seed(wired, regional(link="https://t.test/a"), regional(organizer="B", link="https://t.test/b"))
    wired.ticket_pages.pages = {"https://t.test/a": "Regional Player Ticket €38.00", "https://t.test/b": "Sold out"}
    assert wired.prices.refresh(threading.Event()) == 2
    found = prices(wired)
    assert found["https://t.test/a"].money == Money(3800, "EUR") and not found["https://t.test/a"].manual
    assert found["https://t.test/b"].money is None and found["https://t.test/b"].checked_at == clock()


def test_refresh_uses_the_currency_the_page_declares(wired):
    seed(wired, regional(link="https://t.test/br"))
    wired.ticket_pages.pages = {"https://t.test/br": "Regional Inscrição: 75,00"}
    wired.ticket_pages.currency = "BRL"
    wired.prices.refresh(threading.Event())
    assert prices(wired)["https://t.test/br"].money == Money(7500, "BRL")


def test_refresh_skips_past_removed_and_typed_prices(wired):
    ids = seed(
        wired,
        regional(organizer="Past", date_text="September 1, 2026", link="https://t.test/past"),
        regional(organizer="Typed", link="https://t.test/typed"),
        regional(organizer="Gone", link="https://t.test/gone"),
    )
    wired.prices.set_manual(ids["https://t.test/typed"], "40")
    wired.source.regionals[REG_URL] = [r for r in wired.source.regionals[REG_URL] if r.organizer != "Gone"]
    wired.check.run()
    wired.prices.refresh(threading.Event())
    assert wired.ticket_pages.reads == []


def test_unreachable_page_is_retried_next_time_without_storing_anything(wired):
    seed(wired, regional(link="https://t.test/down"))
    assert wired.prices.refresh(threading.Event()) == 0
    assert prices(wired)["https://t.test/down"] is None
    wired.ticket_pages.pages["https://t.test/down"] = "Price €30"
    wired.prices.refresh(threading.Event())
    assert prices(wired)["https://t.test/down"].money == Money(3000, "EUR")


def test_refresh_honours_stop(wired):
    seed(wired, regional(link="https://t.test/a"))
    stop = threading.Event()
    stop.set()
    assert wired.prices.refresh(stop) == 0 and wired.ticket_pages.reads == []


def test_a_price_typed_during_a_lookup_is_kept(wired):
    ids = seed(wired, regional(link="https://t.test/a"))
    original = wired.ticket_pages.read

    def read_while_user_types(url):
        wired.prices.set_manual(ids[url], "42")
        return original(url)

    wired.ticket_pages.pages = {"https://t.test/a": "Price €38"}
    wired.ticket_pages.read = read_while_user_types
    wired.prices.refresh(threading.Event())
    kept = prices(wired)["https://t.test/a"]
    assert kept.manual and kept.money == Money(4200, "EUR")


@pytest.mark.parametrize(
    ("region", "typed", "expected"),
    [
        ("Europe", "38", Money(3800, "EUR")),
        ("North America", "37", Money(3700, "USD")),
        ("Oceania", "65", Money(6500, "AUD")),
        ("Latin America", "500", Money(50000, "$")),
        ("Europe", "45 GBP", Money(4500, "GBP")),
    ],
)
def test_typed_price_currency_comes_from_the_text_or_the_region(wired, region, typed, expected):
    ids = seed(wired, regional(region=region, link="https://t.test/x"))
    price = wired.prices.set_manual(ids["https://t.test/x"], typed)
    assert price.manual and price.money == expected


def test_typed_price_reuses_the_currency_already_known(wired):
    ids = seed(wired, regional(region="North America", link="https://t.test/ca"))
    wired.ticket_pages.pages = {"https://t.test/ca": "Regional entry $41 CAD"}
    wired.prices.refresh(threading.Event())
    assert wired.prices.set_manual(ids["https://t.test/ca"], "45").money == Money(4500, "CAD")


def test_invalid_typed_price_is_rejected_and_nothing_saved(wired):
    ids = seed(wired, regional(link="https://t.test/x"))
    with pytest.raises(InvalidPrice, match="Not a price"):
        wired.prices.set_manual(ids["https://t.test/x"], "cheap")
    assert prices(wired)["https://t.test/x"] is None


def test_clearing_a_typed_price_hands_it_back_to_lookups(wired):
    ids = seed(wired, regional(link="https://t.test/x"))
    wired.prices.set_manual(ids["https://t.test/x"], "40")
    assert wired.prices.set_manual(ids["https://t.test/x"], "  ") is None
    assert prices(wired)["https://t.test/x"] is None
    wired.ticket_pages.pages = {"https://t.test/x": "Price €38"}
    wired.prices.refresh(threading.Event())
    assert prices(wired)["https://t.test/x"].money == Money(3800, "EUR")
