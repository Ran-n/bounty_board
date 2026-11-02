#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:25.232063
Revised: 2026/11/02 08:40:58.363786

HTML parsing for the official site (en.onepiece-cardgame.com).

There is no API; the pages are static and server-rendered.

- /events/: each event is ``<a href=... class="linkCard">`` with ``<h4>`` title,
  ``<span class="type">`` kinds and ``<p class="linkCardDate">`` period.
- Tournament pages (Regionals, Treasure Cup, Extra Grand Battle, Finals): a run of ``<h5>`` blocks. An
  ``<h5>`` followed by ``Date:`` is one event whose heading is the organizer (or, when a ``<strong>`` name
  follows it in bold, as on the Finals pages' "[Season 1]" headings, that name); any other ``<h5>`` is a region
  header (North America, Europe, ...). ``<h4>`` headings naming a known region are region headers too.
  The venue is its ``Venue:`` line; ended events moved to an "Archive" block drop that label and give the
  address on the line after the date, under a region header marked "【Ended】" (left out of the region).
- Pages without such blocks (conventions, BANDAI CARD GAMES Fest, Official Shop qualifiers) give their
  venues as a ``Location`` / ``Venue`` ``<h4>`` block (one address line per ``<br>``, or one venue per
  ``<li>``; "Booth:" lines dropped) next to a ``Date`` / ``Period`` one, or as ``Date:`` / ``Venue:`` /
  ``Address:`` / ``Location:`` lines. Each venue is one event, organised by the page itself (its ``<h2>``
  title), in the region its address's country belongs to.
- Every venue a page names should become an event. ``venue_count`` counts them independently of the
  event parsing, so a layout the parser doesn't know shows up as missed venues instead of passing silently.
- Regionals prizes: the ``<h3>Prize</h3>`` section, one ``<h4>`` placing
  followed by a ``<ul>`` of items each. ``<h4>`` captions without a list
  (card images further down) are not tiers: they are picture captions, each
  followed by its images (``parse_prize_pictures``).
"""

import html
import re
from urllib.parse import urljoin

from bounty_board.adapters.html_text import text_of, visible_text
from bounty_board.domain.dates import parse_date_range
from bounty_board.domain.events import EventPage, Regional
from bounty_board.domain.preferences import KNOWN_REGIONS
from bounty_board.domain.prizes import PrizeGallery, PrizePicture, PrizeTable, PrizeTier
from bounty_board.domain.registration import find_registration_note
from bounty_board.domain.world_regions import region_of

BASE_URL = "https://en.onepiece-cardgame.com"
EVENTS_URL = BASE_URL + "/events/"

_CARD = re.compile(r'<a\s+href="([^"]+)"\s+class="linkCard"[^>]*>(.*?)</a>', re.S)
_TITLE = re.compile(r"<h4[^>]*>(.*?)</h4>", re.S)
_PERIOD = re.compile(r'class="linkCardDate"[^>]*>(.*?)</p>', re.S)
_KIND = re.compile(r'<span class="type">(.*?)</span>', re.S)
_REGISTRATION_LINK = re.compile(r'href="([^"]+)"[^>]*>\s*Registration\s*<', re.S)
_TICKET_LINK = re.compile(r'href="([^"]+)"[^>]*>\s*(?:<span>\s*)?(?:Tournament\s+)?Tickets?\s*<', re.S | re.I)
_PAGE_TITLE = re.compile(r"<h2[^>]*>(.*?)</h2>", re.S)
_H4 = re.compile(r"<h4[^>]*>(.*?)</h4>", re.S)
_H5 = re.compile(r"<h5>")
_LEAD_NAME = re.compile(r"\s*<(strong|b)\b[^>]*>(.*?)</\1>", re.S)
_DETAIL = re.compile(r"<h4[^>]*>(.*?)</h4>(.*?)(?=<h[1-4]\b|$)", re.S)
_SUBHEADING = re.compile(r"<h[5-6]\b")
_LOCATION_HEADINGS = {"location", "locations", "venue", "venues"}
_DATE_HEADINGS = {"date", "dates", "period"}
_VENUE_LABEL = re.compile(r"\bVenue:")
_ENDED_MARK = re.compile(r"\s*[【\[(]\s*ended\s*[】\])]\s*$", re.I)
"""What an Archive block adds to a region heading: "North America 【Ended】"."""
_LABELLED = re.compile(r"^[A-Za-z][\w ]{0,30}:")
_LINK_WORDS = re.compile(r"\b(?:registration|link)\b", re.I)
_BOOTH = re.compile(r"^booth\b", re.I)
_NEW_BADGE = re.compile(r"\s+NEW!?$")
"""The "NEW!" a venue list puts after a venue just added ("Official Shop Gurnee IL NEW!")."""
_STORE_SEARCH = re.compile(r"\b(?:local|participating) stores?\b|\bTCG\+", re.I)
"""Pages for events held at any store say where to search for one instead of giving a venue."""
_PRIZE_SECTION = re.compile(r"<h3[^>]*>\s*Prizes?\s*</h3>(.*?)(?=<h3[^>]*>|$)", re.S | re.I)
_PRIZE_TIER = re.compile(r"<h4[^>]*>((?:(?!<h4\b).)*?)</h4>\s*(?:<section[^>]*>\s*)?<ul[^>]*>(.*?)</ul>", re.S)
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
    """The events a tournament page lists; a page without listed events yields one per venue it names."""
    return _listed_regionals(page, page_url) or _page_venue_events(page, page_url)


def venue_count(page: str) -> int:
    """How many venues a page names, counted without parsing its events: what ``parse_regionals`` should find."""
    # Every "Venue:" counts, wherever it sits: a layout that runs two venues into one line must not hide one.
    listed = len(_VENUE_LABEL.findall(visible_text(page)))
    return max(listed, len(parse_page_locations(page)))


def parse_page_locations(page: str) -> list[str]:
    """The venues a page without listed events gives, each as one comma-separated address."""
    block = _detail(page, _LOCATION_HEADINGS, stop_at_subheadings=True)
    if block is not None:
        items = _ITEM.findall(block)
        if len(items) > 1:
            found = [_address(text_of(item).splitlines()) for item in items]
        else:
            found = [_address(text_of(block).splitlines())]
    else:
        lines = visible_text(page).splitlines()
        found = [_address([line]) for line in _fields(lines, "Location")] or [
            _address([_field(lines, "Venue") or "", _field(lines, "Address") or ""])
        ]
    return [venue for venue in found if venue]


def parse_page_date(page: str) -> str:
    """The date a page without listed events gives; ``""`` when it doesn't say."""
    block = _detail(page, _DATE_HEADINGS, stop_at_subheadings=False)
    if block is not None:
        lines = text_of(block).splitlines()
        # A "Period" block may name its stages before each date ("Store Qualifier", "August 8, 2026").
        return next((line for line in lines if parse_date_range(line)), " ".join(" ".join(lines).split()))
    return _field(visible_text(page).splitlines(), "Date") or ""


def _page_venue_events(page: str, page_url: str) -> list[Regional]:
    date = parse_page_date(page)
    if not date:
        return []
    title = _PAGE_TITLE.search(page)
    organizer = _one_line(title.group(1)) if title else page_url
    link = _TICKET_LINK.search(page) or _REGISTRATION_LINK.search(page)
    return [
        Regional(
            page_url=page_url,
            region=region_of(venue),
            organizer=organizer,
            date_text=date,
            venue=venue,
            link=urljoin(page_url, html.unescape(link.group(1))) if link else page_url,
        )
        for venue in parse_page_locations(page)
    ]


def _listed_regionals(page: str, page_url: str) -> list[Regional]:
    regions = [(m.start(), name) for m in _H4.finditer(page) if (name := _one_line(m.group(1))) in KNOWN_REGIONS]
    starts = [m.end() for m in _H5.finditer(page)]
    regionals = []
    for start, end in zip(starts, [*starts[1:], len(page)], strict=False):
        heading, _, body = page[start:end].partition("</h5>")
        name = _ENDED_MARK.sub("", text_of(heading).replace("\n", " "))
        lead = _LEAD_NAME.match(body)
        if lead:
            name, body = _one_line(lead.group(2)), body[lead.end() :]
        # Each event sits in its own container; anything after it belongs to the next block.
        lines = text_of(body.split("</div>")[0]).splitlines()
        date = _field(lines, "Date")
        if date is None:
            regions.append((start, name))
            continue
        venue = _field(lines, "Venue") or _unlabelled_venue(lines)
        link = _REGISTRATION_LINK.search(body)
        regionals.append(
            Regional(
                page_url=page_url,
                region=max(((pos, r) for pos, r in regions if pos < start), default=(0, ""))[1],
                organizer=name,
                date_text=date,
                venue=venue.split("Link:")[0].strip().rstrip("."),
                link=urljoin(page_url, html.unescape(link.group(1))) if link else page_url,
                registration_note=find_registration_note(lines),
            )
        )
    return regionals


def _unlabelled_venue(lines: list[str]) -> str:
    """The address an Archive block puts on the line after the date, without a "Venue:" label; empty when the
    line after the date is labelled, a note or a link."""
    stripped = [line.strip() for line in lines]
    after = next((i + 1 for i, line in enumerate(stripped) if line.startswith("Date:")), len(stripped))
    line = stripped[after] if after < len(stripped) else ""
    if not line or _LABELLED.match(line) or line.startswith("*") or _LINK_WORDS.search(line):
        return ""
    return line


def _detail(page: str, headings: set[str], stop_at_subheadings: bool) -> str | None:
    """The content under the first ``<h4>`` whose text is one of ``headings``, up to the next heading."""
    for m in _DETAIL.finditer(page):
        if _one_line(m.group(1)).casefold() in headings:
            body = m.group(2)
            return _SUBHEADING.split(body, maxsplit=1)[0] if stop_at_subheadings else body
    return None


def _address(lines: list[str]) -> str:
    """One venue from its address lines: labels and booth numbers dropped, " - " read as a separator."""
    lines = [line.removeprefix("Venue:").strip() for line in lines]
    if any(_STORE_SEARCH.search(line) for line in lines):
        return ""
    lines = [_NEW_BADGE.sub("", line) for line in lines if not _BOOTH.match(line)]
    parts = [part.strip() for line in lines for part in line.split(" - ")]
    return ", ".join(part for part in parts if part)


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
    return next(iter(_fields(lines, label)), None)


def _fields(lines: list[str], label: str) -> list[str]:
    prefix = label + ":"
    return [line[len(prefix) :].strip() for line in lines if line.startswith(prefix)]
