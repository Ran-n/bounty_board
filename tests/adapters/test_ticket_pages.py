#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.506908
Revised: 2026/11/15 00:18:11.052900

``HttpTicketPages`` against mocked HTTP, with a fake page window for pages behind a bot wall.
"""

import json
import logging

import httpx
import pytest
import respx

from bounty_board.adapters.http_identity import BROWSER_USER_AGENT
from bounty_board.adapters.page_window import PageWindowError
from bounty_board.adapters.ticket_pages import HttpTicketPages, offer_lines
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
    assert route.calls.last.request.headers["User-Agent"] == BROWSER_USER_AGENT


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


@respx.mock
def test_blocked_page_logs_one_line_with_the_status(pages, caplog):
    respx.get(URL).respond(403)
    with pytest.raises(TicketPageError, match="HTTP 403 Forbidden"):
        pages.read(URL)
    (record,) = [r for r in caplog.records if r.name == "bounty_board.adapters.ticket_pages"]
    assert record.levelname == "WARNING"
    assert record.getMessage() == f"ticket page {URL} unavailable: HTTP 403 Forbidden"


@respx.mock
@pytest.mark.parametrize(("header", "wall"), [("X-DataDome", "DataDome"), ("cf-mitigated", "Cloudflare")])
def test_bot_wall_is_logged_at_info_not_as_a_fault(pages, caplog, header, wall):
    caplog.set_level(logging.INFO)
    respx.get(URL).respond(403, headers={header: "protected"})
    with pytest.raises(TicketPageError, match="HTTP 403 Forbidden"):
        pages.read(URL)
    (record,) = [r for r in caplog.records if r.name == "bounty_board.adapters.ticket_pages"]
    assert record.levelname == "INFO"
    assert record.getMessage() == f"ticket page {URL} refuses scripted visitors ({wall} bot wall): HTTP 403 Forbidden"


@respx.mock
def test_bot_wall_header_on_other_status_is_still_a_fault(pages, caplog):
    respx.get(URL).respond(500, headers={"X-DataDome": "protected"})
    with pytest.raises(TicketPageError):
        pages.read(URL)
    assert [r.levelname for r in caplog.records if r.name == "bounty_board.adapters.ticket_pages"] == ["WARNING"]


@respx.mock
def test_bot_wall_on_linked_eventbrite_page_keeps_the_organizer_page(pages, caplog):
    caplog.set_level(logging.INFO)
    respx.get(URL).respond(200, text='<a href="https://www.eventbrite.com/e/regional-1">Tickets €20</a>')
    respx.get("https://www.eventbrite.com/e/regional-1").respond(403, headers={"X-DataDome": "protected"})
    assert pages.read(URL).text == "Tickets €20"
    assert [r.levelname for r in caplog.records if r.name == "bounty_board.adapters.ticket_pages"] == ["INFO"]


class FakeBrowser:
    """The page window: ``pages`` maps a URL to its HTML; any other URL fails."""

    def __init__(self, pages: dict[str, str]) -> None:
        self.pages = pages
        self.read_urls: list[str] = []

    def read(self, url: str) -> str:
        self.read_urls.append(url)
        if url not in self.pages:
            raise PageWindowError("still behind the bot wall's challenge after 30 s")
        return self.pages[url]


@pytest.fixture
def browser():
    return FakeBrowser({URL: HUMANITIX})


@pytest.fixture
def pages_with_browser(browser):
    with httpx.Client() as client:
        yield HttpTicketPages(client, browser=browser)


@respx.mock
def test_a_page_behind_a_bot_wall_is_read_in_the_page_window(pages_with_browser, browser, caplog):
    caplog.set_level(logging.INFO)
    respx.get(URL).respond(403, headers={"X-DataDome": "protected"})
    page = pages_with_browser.read(URL)
    assert page.text.splitlines()[0] == "Regionals Competitor Entry Price: 65 AUD"
    assert browser.read_urls == [URL]
    assert [r.levelname for r in caplog.records if r.name == "bounty_board.adapters.ticket_pages"] == ["INFO"]


@respx.mock
def test_a_page_the_window_cannot_read_either_is_a_warning(pages_with_browser, browser, caplog):
    browser.pages = {}
    respx.get(URL).respond(403, headers={"X-DataDome": "protected"})
    with pytest.raises(TicketPageError, match="challenge"):
        pages_with_browser.read(URL)
    warning = [r for r in caplog.records if r.levelname == "WARNING"]
    assert [r.getMessage() for r in warning] == [
        f"ticket page {URL} unavailable in the page window: still behind the bot wall's challenge after 30 s"
    ]


@respx.mock
@pytest.mark.parametrize("response", [httpx.Response(403), httpx.Response(500, headers={"X-DataDome": "x"})])
def test_only_a_bot_wall_sends_the_page_to_the_window(pages_with_browser, browser, response):
    respx.get(URL).mock(return_value=response)
    with pytest.raises(TicketPageError):
        pages_with_browser.read(URL)
    assert browser.read_urls == []


@respx.mock
def test_a_linked_page_behind_a_bot_wall_is_read_in_the_window_too(pages_with_browser, browser):
    linked = "https://www.eventbrite.com/e/regional-1"
    browser.pages = {linked: EVENTBRITE}
    respx.get(URL).respond(200, text=f'<a href="{linked}">Tickets</a>')
    respx.get(linked).respond(403, headers={"X-DataDome": "protected"})
    assert pages_with_browser.read(URL).text.splitlines()[0] == "One Piece Offline Regional - Knoxville Price: 37.0 USD"


@respx.mock
def test_network_error_log_names_the_error(pages, caplog):
    respx.get(URL).mock(side_effect=httpx.ConnectTimeout("slow"))
    with pytest.raises(TicketPageError):
        pages.read(URL)
    assert f"ticket page {URL} unavailable: ConnectTimeout: slow" in caplog.messages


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


@pytest.mark.regression
@pytest.mark.parametrize("kind", [["Product", "Thing"], [["Offer"]], {"a": 1}, 7, None])
def test_a_type_that_is_not_one_name_is_no_offer_and_no_crash(kind):
    """A list-valued ``@type`` without an offer raised TypeError (a list tested against a set), which ended the
    ticket-price refresh for every later Regional."""
    data = {"@type": kind, "name": "Regional", "offers": {"@type": "Offer", "price": 5, "priceCurrency": "EUR"}}
    page = f'<script type="application/ld+json">{json.dumps(data)}</script>'
    assert offer_lines(page) == ["Regional Price: 5 EUR"]


def test_a_type_listing_an_offer_among_others_is_an_offer():
    data = {"@type": ["Thing", "Offer"], "name": "Entry", "price": "12", "priceCurrency": "GBP"}
    assert offer_lines(f'<script type="application/ld+json">{json.dumps(data)}</script>') == ["Entry Price: 12 GBP"]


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


@pytest.mark.regression
def test_an_address_httpx_cannot_parse_is_a_ticket_page_error(pages):
    """An organizer link with a control character raised httpx.InvalidURL and stopped the price lookup."""
    with pytest.raises(TicketPageError):
        pages.read("https://tickets.test/a\x00b")
