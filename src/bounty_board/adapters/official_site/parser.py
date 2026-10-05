#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.232063
Revised: 2026/10/05 11:14:40.454539

HTML parsing for the official site (en.onepiece-cardgame.com).

There is no API; the pages are static and server-rendered.

- /events/: each event is ``<a href=... class="linkCard">`` with ``<h4>`` title,
  ``<span class="type">`` kinds and ``<p class="linkCardDate">`` period.
- Tournament pages (Regionals, Treasure Cup, Extra Grand Battle): a run of ``<h5>`` blocks. An ``<h5>`` followed by
  ``Date:`` is one event whose heading is the organizer; any other ``<h5>`` is
  a region header (North America, Europe, ...).
- Regionals prizes: the ``<h3>Prize</h3>`` section, one ``<h4>`` placing
  followed by a ``<ul>`` of items each. ``<h4>`` captions without a list
  (card images further down) are not tiers: they are picture captions, each
  followed by its images (``parse_prize_pictures``).
"""

import html
import re
from urllib.parse import urljoin

from bounty_board.adapters.html_text import text_of
from bounty_board.domain.events import EventPage, Regional
from bounty_board.domain.prizes import PrizeGallery, PrizePicture, PrizeTable, PrizeTier
from bounty_board.domain.registration import find_registration_note

BASE_URL = "https://en.onepiece-cardgame.com"
EVENTS_URL = BASE_URL + "/events/"

_CARD = re.compile(r'<a\s+href="([^"]+)"\s+class="linkCard"[^>]*>(.*?)</a>', re.S)
_TITLE = re.compile(r"<h4[^>]*>(.*?)</h4>", re.S)
_PERIOD = re.compile(r'class="linkCardDate"[^>]*>(.*?)</p>', re.S)
_KIND = re.compile(r'<span class="type">(.*?)</span>', re.S)
_REGISTRATION_LINK = re.compile(r'href="([^"]+)"[^>]*>\s*Registration\s*<', re.S)
_PRIZE_SECTION = re.compile(r"<h3[^>]*>\s*Prizes?\s*</h3>(.*?)(?=<h3[^>]*>|$)", re.S | re.I)
_PRIZE_TIER = re.compile(r"<h4[^>]*>(.*?)</h4>\s*(?:<section[^>]*>\s*)?<ul[^>]*>(.*?)</ul>", re.S)
_ITEM = re.compile(r"<li[^>]*>(.*?)</li>", re.S)
_CAPTION_OR_IMAGE = re.compile(r"<h4[^>]*>(.*?)</h4>|<img\b[^>]*?\bsrc=\"([^\"]+)\"", re.S)


def parse_event_pages(page: str) -> list[EventPage]:
    pages: dict[str, EventPage] = {}
    for m in _CARD.finditer(page):
        url = urljoin(EVENTS_URL, html.unescape(m.group(1)))
        block = m.group(2)
        title = _TITLE.search(block)
        period = _PERIOD.search(block)
        pages[url] = EventPage(
            url=url,
            title=text_of(title.group(1)) if title else url,
            kind=", ".join(text_of(k) for k in _KIND.findall(block)),
            period=text_of(period.group(1)).removeprefix("Event Period:").strip() if period else "",
        )
    return list(pages.values())


def is_tournament_page(page: EventPage) -> bool:
    """Pages that may list tournaments with venues: tagged "Tournament", or a Regionals page."""
    return "tournament" in page.kind.casefold() or "regional" in page.url.casefold()


def parse_regionals(page: str, page_url: str) -> list[Regional]:
    regionals, region = [], ""
    for part in page.split("<h5>")[1:]:
        heading, _, rest = part.partition("</h5>")
        name = text_of(heading).replace("\n", " ")
        body = rest.split("<h5>")[0]
        # Each event sits in its own container; anything after it belongs to the next block.
        lines = text_of(body.split("</div>")[0]).splitlines()
        date = _field(lines, "Date")
        if date is None:
            region = name
            continue
        venue = _field(lines, "Venue") or ""
        link = _REGISTRATION_LINK.search(body)
        regionals.append(
            Regional(
                page_url=page_url,
                region=region,
                organizer=name,
                date_text=date,
                venue=venue.split("Link:")[0].strip().rstrip("."),
                link=html.unescape(link.group(1)) if link else page_url,
                registration_note=find_registration_note(lines),
            )
        )
    return regionals


def parse_prizes(page: str) -> PrizeTable:
    """The prize table of a Regionals page; empty when the page has none."""
    section = _PRIZE_SECTION.search(page)
    if section is None:
        return ()
    tiers = []
    for heading, items in _PRIZE_TIER.findall(section.group(1)):
        label = _one_line(heading)
        listed = tuple(item for item in map(_one_line, _ITEM.findall(items)) if item)
        if label and listed:
            tiers.append(PrizeTier(label, listed))
    return tuple(tiers)


def parse_prize_pictures(page: str) -> PrizeGallery:
    """Captioned prize images from the prize section; captions without images are left out."""
    section = _PRIZE_SECTION.search(page)
    if section is None:
        return ()
    groups: list[tuple[str, list[str]]] = []
    for caption, src in _CAPTION_OR_IMAGE.findall(section.group(1)):
        if caption:
            groups.append((_one_line(caption), []))
        elif groups:
            url = urljoin(BASE_URL, html.unescape(src))
            if url not in groups[-1][1]:
                groups[-1][1].append(url)
    return tuple(PrizePicture(caption, tuple(urls)) for caption, urls in groups if caption and urls)


def _one_line(fragment: str) -> str:
    return " ".join(text_of(fragment).split())


def _field(lines: list[str], label: str) -> str | None:
    prefix = label + ":"
    for line in lines:
        if line.startswith(prefix):
            return line[len(prefix) :].strip()
    return None
