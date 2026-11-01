#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.573449
Revised: 2026/11/01 17:05:21.809488

Entry prices: automatic lookups after a check.
"""

import threading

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
    assert found["https://t.test/a"].money == Money(3800, "EUR")
    assert found["https://t.test/b"].money is None and found["https://t.test/b"].checked_at == clock()


def test_refresh_uses_the_currency_the_page_declares(wired):
    seed(wired, regional(link="https://t.test/br"))
    wired.ticket_pages.pages = {"https://t.test/br": "Regional Inscrição: 75,00"}
    wired.ticket_pages.currency = "BRL"
    wired.prices.refresh(threading.Event())
    assert prices(wired)["https://t.test/br"].money == Money(7500, "BRL")


def test_refresh_skips_past_and_removed(wired):
    seed(
        wired,
        regional(organizer="Past", date_text="September 1, 2026", link="https://t.test/past"),
        regional(organizer="Gone", link="https://t.test/gone"),
    )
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


def test_refresh_updates_a_known_price(wired):
    seed(wired, regional(link="https://t.test/a"))
    wired.ticket_pages.pages = {"https://t.test/a": "Price €38"}
    wired.prices.refresh(threading.Event())
    wired.ticket_pages.pages = {"https://t.test/a": "Price €42"}
    wired.prices.refresh(threading.Event())
    assert prices(wired)["https://t.test/a"].money == Money(4200, "EUR")


def test_ticket_pages_are_read_side_by_side(wired, monkeypatch):
    seed(wired, regional(link="https://t.test/a"), regional(organizer="B", link="https://t.test/b"))
    wired.ticket_pages.pages = {"https://t.test/a": "Ticket €38", "https://t.test/b": "Ticket €40"}
    barrier, read = threading.Barrier(2), wired.ticket_pages.read

    def waiting(url):
        barrier.wait(timeout=5)  # one page after the other would break the barrier
        return read(url)

    monkeypatch.setattr(wired.ticket_pages, "read", waiting)
    assert wired.prices.refresh(threading.Event()) == 2
    assert {link: p.money.label() for link, p in prices(wired).items()} == {
        "https://t.test/a": "€38",
        "https://t.test/b": "€40",
    }
