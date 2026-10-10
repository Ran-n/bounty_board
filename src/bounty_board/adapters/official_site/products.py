#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 14:51:27.925225
Revised: 2026/10/09 15:48:41.540164

HTML parsing for the official site's product list (/products/).

Server-rendered and paged (``?page=N``, about 12 products a page; the pager
gives the last page in ``<span class="pageMax">``). Each product is
``<li class="linkListColBox" data-cat="boosters|decks|others">`` holding a link
to its page, a lazy-loaded ``<img data-src>``, ``<span class="linkListColTag">``
shop tags, an ``<h4 class="linkListColTitle">`` title, the release date as
``<time datetime="YYYY-MM-DD">`` (missing for made-to-order goods) and the
price in ``<p class="linkListColPrice">…<span class="data">``. Pictures put up
since the 2026 site redesign sit under a dated path
(``/onepiececg/bccard/en/products/2026/09/28/…``): the day the product was
put up. Older ones (``/renewal/images/products/…``) carry no date.

A product's own page comes in two layouts, read by ``parse_product_page``:

- since 2026: a lead (``mvColLead`` or the ``articleColHead`` paragraph), a
  FEATURES block of ``text-area`` texts and pictures, and PRODUCT DETAILS: a
  picture slider and ``<dl><dt>label</dt><dd>value</dd></dl>`` facts in
  ``detailColStatus``, then a ``<ul>`` of fine print;
- before: a ``topCatchphrase``, sections with ``<p class="mtM">`` texts and
  card pictures, and ``prodStatusBox`` facts (``<h4 class="prodStatusTit">``
  label, the rest its value).

Related products and news at the bottom of either are left out.
"""

import datetime as dt
import html
import re
from urllib.parse import urljoin

from bounty_board.adapters.html_text import text_of
from bounty_board.adapters.official_site.parser import BASE_URL
from bounty_board.domain.products import Product, ProductDetails

PRODUCTS_URL = BASE_URL + "/products/"

_ITEM = re.compile(r'<li\s+class="linkListColBox"(?:\s+data-cat="([^"]*)")?[^>]*>(.*?)</li>', re.S)
_LINK = re.compile(r'<a\s+href="([^"]+)"', re.S)
_IMAGE = re.compile(r'<img\b[^>]*?\bdata-src="([^"]+)"', re.S)
_TAG = re.compile(r'class="linkListColTag"[^>]*>(.*?)</span>', re.S)
_TITLE = re.compile(r'<h4\s+class="linkListColTitle"[^>]*>(.*?)</h4>', re.S)
_RELEASE = re.compile(r'<time\b[^>]*\bdatetime="(\d{4}-\d{2}-\d{2})"', re.S)
_PRICE = re.compile(r'class="linkListColPrice"[^>]*>.*?<span class="data">(.*?)</span>', re.S)
_PAGE_MAX = re.compile(r'class="pageMax"[^>]*>\s*(\d+)\s*<', re.S)
_UPLOAD_DAY = re.compile(r"/products?/(\d{4})/(\d{2})/(\d{2})/")


def page_url(number: int) -> str:
    return PRODUCTS_URL if number <= 1 else f"{PRODUCTS_URL}?page={number}"


def page_count(page: str) -> int:
    """How many pages the list has (1 when the pager is missing)."""
    found = _PAGE_MAX.search(page)
    return max(1, int(found.group(1))) if found else 1


def parse_products(page: str) -> list[Product]:
    """The products on one page of the list, in its order; items without a link or title are skipped."""
    found = []
    for item in _ITEM.finditer(page):
        category, block = item.group(1) or "", item.group(2)
        link, title = _LINK.search(block), _TITLE.search(block)
        if link is None or title is None or not text_of(title.group(1)):
            continue
        image, release, price = _IMAGE.search(block), _RELEASE.search(block), _PRICE.search(block)
        found.append(
            Product(
                link=urljoin(PRODUCTS_URL, html.unescape(link.group(1))),
                title=text_of(title.group(1)),
                category=category.strip().casefold(),
                release_date=_date(release.group(1)) if release else None,
                price=text_of(price.group(1)) if price else "",
                image=urljoin(PRODUCTS_URL, html.unescape(image.group(1))) if image else "",
                tags=tuple(text for tag in _TAG.finditer(block) if (text := text_of(tag.group(1)))),
                listed_on=_upload_day(image.group(1)) if image else None,
            )
        )
    return found


def _upload_day(src: str) -> dt.date | None:
    found = _UPLOAD_DAY.search(src)
    return _date("-".join(found.groups())) if found else None


def _date(text: str) -> dt.date | None:
    try:
        return dt.date.fromisoformat(text)
    except ValueError:
        return None


_MAIN = re.compile(r"<main\b.*?</main>", re.S)
_HIDDEN = re.compile(r"<(script|style|noscript)\b.*?</\1\s*>|<!--.*?-->", re.S | re.I)
_RELATED = re.compile(r'<(?:section|div)\s+class="(?:relatedCol|infoCol)\b')
_ANY_IMAGE = re.compile(r"<img\b[^>]*>", re.S)
_SRC = re.compile(r'\b(data-src|src)="([^"]+)"')
_NOT_A_PICTURE = re.compile(r"img_thumbnail|/bg_|/common/|bnr|logo|icon|\.svg\b", re.I)
"""Placeholders, backgrounds, banners, arrows and other products' thumbnails."""
_LEAD = re.compile(
    r'class="(?:mvColLead|topCatchphrase)"[^>]*>(.*?)</div>'
    r'|class="articleColHead"[^>]*>.*?</h2>(.*?)</div>'
    r'|class="text-area"[^>]*>(.*?)</div>'
    r'|<p class="mtM">(.*?)</p>',
    re.S,
)
_NEW_FACTS = re.compile(r'class="detailColStatus"(.*?)</section>', re.S)
_DT_DD = re.compile(r"<dt[^>]*>(.*?)</dt>\s*<dd[^>]*>(.*?)</dd>", re.S)
_OLD_FACT = re.compile(
    r'class="prodStatusTit"[^>]*>(.*?)</h4>(.*?)(?=<div class="prodStatusBox"|<div class="commonNoticeBox|</section>)',
    re.S,
)
_ITEM_TEXT = re.compile(r"<li[^>]*>(.*?)</li>", re.S)
_BULLET = "・"


def parse_product_page(page: str, url: str) -> ProductDetails:
    """What a product's page says beyond the list (see the module notes); empty parts when it says nothing."""
    found = _MAIN.search(page)
    main = _HIDDEN.sub(" ", found.group(0) if found else page)
    related = _RELATED.search(main)
    main = main[: related.start()] if related else main
    facts = _facts(main)
    in_facts = {line for _, value in facts for line in value.splitlines()}
    notes = _unique(text for item in _ITEM_TEXT.finditer(main) if (text := text_of(item.group(1))).startswith("*"))
    return ProductDetails(
        lead=_unique(
            line
            for m in _LEAD.finditer(main)
            for line in text_of(next(g for g in m.groups() if g is not None)).splitlines()
        ),
        facts=facts,
        notes=tuple(n for n in notes if n not in in_facts),
        pictures=_pictures(main, url),
    )


def _facts(main: str) -> tuple[tuple[str, str], ...]:
    pairs = [(dt, dd) for block in _NEW_FACTS.finditer(main) for dt, dd in _DT_DD.findall(block.group(1))]
    pairs += _OLD_FACT.findall(main)
    facts = []
    for label, value in pairs:
        lines = [line.removeprefix(_BULLET).strip() for line in text_of(value).splitlines()]
        name, text = text_of(label), "\n".join(line for line in lines if line)
        if name and text:
            facts.append((name, text))
    return tuple(dict.fromkeys(facts))


def _pictures(main: str, url: str) -> tuple[str, ...]:
    found = []
    for tag in _ANY_IMAGE.finditer(main):
        sources = dict(_SRC.findall(tag.group(0)))
        src = sources.get("data-src") or sources.get("src")
        if src and not _NOT_A_PICTURE.search(src):
            found.append(urljoin(url, html.unescape(src)))
    return _unique(found)


def _unique(texts) -> tuple[str, ...]:
    return tuple(dict.fromkeys(t for t in texts if t))
