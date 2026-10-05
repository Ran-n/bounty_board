#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.506908
Revised: 2026/10/05 11:14:48.651020

``HttpTicketPages`` against mocked HTTP.
"""

import httpx
import pytest
import respx

from bounty_board.adapters.ticket_pages import BROWSER_UA, HttpTicketPages, offer_lines
from bounty_board.application.ports.tickets import TicketPageError

URL = "https://tickets.test/regional"


@pytest.fixture
def pages():
    with httpx.Client() as client:
        yield HttpTicketPages(client)


@respx.mock
def test_reads_visible_text_and_declared_currency(pages):
    route = respx.get(URL).respond(
        200, html='<script>{"currency":"BRL"}</script><p>Inscrição: 75,00</p><script>var x="€9";</script>'
    )
    page = pages.read(URL)
    assert page.text == "Inscrição: 75,00" and page.currency == "BRL"
    assert route.calls.last.request.headers["User-Agent"] == BROWSER_UA


@respx.mock
def test_follows_redirects(pages):
    respx.get(URL).respond(302, headers={"Location": "https://tickets.test/final"})
    respx.get("https://tickets.test/final").respond(200, text="Price €38")
    assert pages.read(URL).text == "Price €38"


@respx.mock
@pytest.mark.parametrize("response", [httpx.Response(403), httpx.Response(500)])
def test_http_errors_become_ticket_page_errors(pages, response):
    respx.get(URL).mock(return_value=response)
    with pytest.raises(TicketPageError, match="tickets.test"):
        pages.read(URL)


@respx.mock
def test_network_errors_become_ticket_page_errors(pages):
    respx.get(URL).mock(side_effect=httpx.ConnectTimeout("slow"))
    with pytest.raises(TicketPageError):
        pages.read(URL)


HUMANITIX = """<script type="application/ld+json">
{"@type":"Event","name":"Championship 2026 MELBOURNE Regional",
 "offers":[{"@type":"Offer","name":"Regionals Competitor Entry","price":65,"priceCurrency":"AUD"},
           {"@type":"Offer","name":"Spectator","price":0,"priceCurrency":"AUD"}]}
</script><p>Get Tickets</p>"""
EVENTBRITE = """<script type="application/ld+json">[{"@type":"Event","name":"One Piece Offline Regional - Knoxville",
 "offers":[{"@type":"AggregateOffer","lowPrice":"37.0","highPrice":"37.0","priceCurrency":"USD"}]}]</script>"""


def test_offer_lines_name_each_offer_and_fall_back_to_the_event_name():
    assert offer_lines(HUMANITIX) == [
        "Regionals Competitor Entry Price: 65 AUD",
        "Spectator Price: 0 AUD",
    ]
    assert offer_lines(EVENTBRITE) == ["One Piece Offline Regional - Knoxville Price: 37.0 USD"]


def test_offer_lines_ignore_broken_or_priceless_data():
    page = (
        '<script type="application/ld+json">{not json</script>'
        '<script type="application/ld+json">{"@type":"Offer","name":"Free?"}</script>'
    )
    assert offer_lines(page) == []


@respx.mock
def test_structured_offers_come_first_in_the_text(pages):
    respx.get(URL).respond(200, html=HUMANITIX)
    assert pages.read(URL).text.splitlines()[0] == "Regionals Competitor Entry Price: 65 AUD"


@respx.mock
def test_linked_eventbrite_pages_are_read_when_the_page_has_no_offers(pages):
    linked = "https://www.eventbrite.com/e/one-piece-offline-regional-knoxville-tn-tickets-1"
    respx.get(URL).respond(200, html=f'<a href="{linked}">Click Here</a><a href="{linked}">again</a>')
    route = respx.get(linked).respond(200, html=EVENTBRITE)
    page = pages.read(URL)
    assert page.text.splitlines()[0] == "One Piece Offline Regional - Knoxville Price: 37.0 USD"
    assert route.call_count == 1  # duplicate links are read once


@respx.mock
def test_an_unreachable_linked_page_is_skipped(pages):
    linked = "https://www.eventbrite.com/e/gone-1"
    respx.get(URL).respond(200, html=f'<a href="{linked}">x</a><p>Price €30</p>')
    respx.get(linked).respond(404)
    assert pages.read(URL).text == "x Price €30"  # inline link text runs into the next line's text


@respx.mock
def test_links_are_not_followed_when_the_page_has_its_own_offers(pages):
    respx.get(URL).respond(200, html=HUMANITIX + '<a href="https://www.eventbrite.com/e/other-2">x</a>')
    route = respx.get("https://www.eventbrite.com/e/other-2")
    pages.read(URL)
    assert not route.called
