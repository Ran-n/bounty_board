#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.232063
Revised: 2026/10/04 16:55:58.907260

HTML parsing for the official site (en.onepiece-cardgame.com).

There is no API; the pages are static and server-rendered.

- /events/: each event is ``<a href=... class="linkCard">`` with ``<h4>`` title,
  ``<span class="type">`` kinds and ``<p class="linkCardDate">`` period.
- Regionals pages: a run of ``<h5>`` blocks. An ``<h5>`` followed by
  ``Date:`` is one event whose heading is the organizer; any other ``<h5>`` is
  a region header (North America, Europe, ...).
"""

import html
import re
from urllib.parse import urljoin

from bounty_board.domain.events import EventPage, Regional
from bounty_board.domain.registration import find_registration_note

BASE_URL = "https://en.onepiece-cardgame.com"
EVENTS_URL = BASE_URL + "/events/"

_CARD = re.compile(r'<a\s+href="([^"]+)"\s+class="linkCard"[^>]*>(.*?)</a>', re.S)
_TITLE = re.compile(r"<h4[^>]*>(.*?)</h4>", re.S)
_PERIOD = re.compile(r'class="linkCardDate"[^>]*>(.*?)</p>', re.S)
_KIND = re.compile(r'<span class="type">(.*?)</span>', re.S)
_REGISTRATION_LINK = re.compile(r'href="([^"]+)"[^>]*>\s*Registration\s*<', re.S)
_INVISIBLE = dict.fromkeys(map(ord, "​‌‍﻿"), None)


def text_of(fragment: str) -> str:
    """HTML fragment to plain text: one line per ``<br>``/block, whitespace collapsed."""
    t = re.sub(r"<br\s*/?>|</(?:p|dd|dt|li|div)>", "\n", fragment, flags=re.I)
    t = re.sub(r"<[^>]+>", " ", t)
    t = html.unescape(t).translate(_INVISIBLE)
    lines = (re.sub(r"[ \t\xa0]+", " ", line).strip() for line in t.splitlines())
    return "\n".join(line for line in lines if line)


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


def is_regionals_page(url: str) -> bool:
    return "regional" in url.lower()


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


def _field(lines: list[str], label: str) -> str | None:
    prefix = label + ":"
    for line in lines:
        if line.startswith(prefix):
            return line[len(prefix) :].strip()
    return None
