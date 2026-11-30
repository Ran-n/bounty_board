#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 14:51:28.266550
Revised: 2026/11/15 00:18:05.483840

The official product list: parsing one page, and reading every page.
"""

import datetime as dt
import threading

import httpx
import pytest
import respx

from bounty_board.adapters.official_site import source as source_module
from bounty_board.adapters.official_site.client import FetchError, SiteClient
from bounty_board.adapters.official_site.products import (
    PRODUCTS_URL,
    page_count,
    page_url,
    parse_product_page,
    parse_products,
)
from bounty_board.adapters.official_site.source import OfficialSite
from bounty_board.application.ports.site import SiteLayoutError, SourceError
from bounty_board.domain.products import Product, ProductDetails

ITEM = """
<li class="linkListColBox" data-cat="{cat}">
  <a href="{href}" class="linkListColItem">
    <div class="linkListColThumb"><img class="lazy" src="/placeholder.webp" data-src="/img/item.webp?_=1" alt=""></div>
    <div class="linkListColDetail">
      <div class="linkListColHead"><span class="linkListColCat">X</span>{tags}</div>
      <h4 class="linkListColTitle">{title}</h4>
      {date}
      {price}
    </div>
  </a>
</li>
"""
PRICE = '<p class="linkListColPrice"><span class="head">MSRP</span><span class="data">{}</span></p>'
NINE_DOLLARS = PRICE.format("USD $9.00")


def item(title="Title", href="/products/x.html", cat="others", tags="", date="", price=NINE_DOLLARS):
    return ITEM.format(title=title, href=href, cat=cat, tags=tags, date=date, price=price)


@pytest.fixture
def site():
    with httpx.Client() as client:
        yield OfficialSite(SiteClient(client))


def test_parses_every_product_on_a_real_page(fixture_html):
    products = parse_products(fixture_html("products.html"))
    assert len(products) == 12
    first = products[0]
    assert first == Product(
        link="https://en.onepiece-cardgame.com/products/3rd_anniversary_set_cn.html",
        title="Chinese 3rd Anniversary Set",
        category="others",
        release_date=None,
        price="USD $100.00",
        image=first.image,
        tags=("PREMIUM BANDAI",),
    )
    assert first.image.startswith("https://en.onepiece-cardgame.com/onepiececg/bccard/en/products/")
    booster = next(p for p in products if "[OP-18]" in p.title)
    assert booster.title == "BOOSTER PACK -THE DOMINANCE OF GOD- [OP-18]"  # double space collapsed
    assert booster.category == "boosters"
    assert booster.release_date == dt.date(2026, 11, 20)
    assert booster.price == "USD $4.99 per pack"
    assert booster.tags == ()
    assert products[1].title == "Premium Card Collection -Ace & Sabo & Luffy-"  # entities decoded
    assert first.listed_on == dt.date(2026, 7, 24)  # from the picture's dated path


def test_last_page_shares_links_between_products(fixture_html):
    products = parse_products(fixture_html("products_last.html"))
    assert len(products) == 4
    assert products[0].link == products[1].link
    assert products[0].title != products[1].title
    assert {p.category for p in products} == {"decks", "others"}
    assert all(p.listed_on is None for p in products)  # pictures from before the redesign carry no date


def test_page_count_reads_the_pager(fixture_html):
    assert page_count(fixture_html("products.html")) == 18
    assert page_count("<html>no pager</html>") == 1
    assert page_count('<span class="pageMax">0</span>') == 1


def test_page_urls():
    assert page_url(1) == PRODUCTS_URL
    assert page_url(3) == PRODUCTS_URL + "?page=3"


def test_odd_spaces_in_prices_and_titles_are_cleaned():
    (p,) = parse_products(item(title=" A  &amp; B ", price=PRICE.format("USD&nbsp;$10.00​")))
    assert p.title == "A & B" and p.price == "USD $10.00"


def test_missing_price_date_and_category_stay_empty():
    (p,) = parse_products(item(price="", cat=""))
    assert p.price == "" and p.release_date is None and p.category == ""


def test_items_without_a_title_are_skipped():
    assert parse_products(item(title="  ")) == []


def test_bad_release_date_is_left_out():
    (p,) = parse_products(item(date='<time class="newsDate" datetime="2026-13-40">?</time>'))
    assert p.release_date is None


def test_tags_keep_their_order():
    tags = (
        '<span class="linkListColTag">North America Exclusive</span><span class="linkListColTag">PREMIUM BANDAI</span>'
    )
    (p,) = parse_products(item(tags=tags))
    assert p.tags == ("North America Exclusive", "PREMIUM BANDAI")


def test_relative_links_become_absolute():
    (p,) = parse_products(item(href="decks/st12.php"))
    assert p.link == "https://en.onepiece-cardgame.com/products/decks/st12.php"
    assert p.image == "https://en.onepiece-cardgame.com/img/item.webp?_=1"


@respx.mock
def test_fetch_products_reads_every_page_in_order(site, fixture_html):
    respx.get(PRODUCTS_URL, params={"page": "18"}).respond(200, text=fixture_html("products_last.html"))
    respx.get(url__regex=r".*/products/(\?page=\d+)?$").respond(200, text=fixture_html("products.html"))
    products = site.fetch_products()
    assert len(products) == 17 * 12 + 4
    assert products[-1].title == "Playmat and Card Case set -25th Edition-"


@respx.mock
def test_fetch_products_stops_at_the_page_limit(site, fixture_html, monkeypatch):
    monkeypatch.setattr(source_module, "MAX_PRODUCT_PAGES", 2)
    route = respx.get(url__regex=r".*/products/(\?page=\d+)?$").respond(200, text=fixture_html("products.html"))
    assert len(site.fetch_products()) == 24
    assert route.call_count == 2


@respx.mock
def test_an_empty_product_list_is_a_layout_error(site):
    respx.get(PRODUCTS_URL).respond(200, text="<html>redesigned</html>")
    with pytest.raises(SiteLayoutError):
        site.fetch_products()


@respx.mock
def test_a_page_that_fails_fails_the_whole_read(site, fixture_html):
    respx.get(PRODUCTS_URL, params={"page": "2"}).respond(503)
    two_pages = fixture_html("products.html").replace('class="pageMax">18<', 'class="pageMax">2<')
    respx.get(PRODUCTS_URL).respond(200, text=two_pages)
    with pytest.raises(FetchError) as info:
        site.fetch_products()
    assert isinstance(info.value, SourceError)


# ------------------------------------------------------------------ a product's own page

OP18_PAGE = "https://en.onepiece-cardgame.com/products/op18.html"
ST01_PAGE = "https://en.onepiece-cardgame.com/products/decks/st01-04.php"


def test_a_2026_page_gives_lead_facts_notes_and_pictures(fixture_html):
    d = parse_product_page(fixture_html("product_page.html"), OP18_PAGE)
    assert d.lead[0] == "The World Government's Greatest Power Has Arrived…!"
    assert "Saint Gunko and Saint Shamrock make their ONE PIECE CARD GAME debut!" in d.lead
    assert d.facts == (
        ("Release Date", "November 20, 2026\n*Tournament Legal after 7 days."),
        ("MSRP", "USD $4.99 per pack"),
        ("Contents", "127+1 types in total"),
    )
    assert "*The illustration may differ somewhat from the final product." in d.notes
    assert not any("Apple" in n or "Google" in n for n in d.notes)  # the site footer is left out
    assert len(d.pictures) == 4 and all(
        p.startswith("https://en.onepiece-cardgame.com/onepiececg/") for p in d.pictures
    )
    assert not any("bg_mv" in p or "logo" in p or "thumbnail" in p for p in d.pictures)


def test_an_older_page_gives_its_card_pictures_and_status_boxes(fixture_html):
    d = parse_product_page(fixture_html("product_page_old.html"), ST01_PAGE)
    assert [label for label, _ in d.facts] == ["Product Name", "Release Date", "MSRP", "Contents", "Rarities"]
    assert dict(d.facts)["Contents"].startswith("Constructed Deck x 1 (51 cards)\nDON!! Cards x 10")  # bullets dropped
    assert (
        dict(d.facts)["Rarities"] == "Leader Card x 1\nSuper Rare x 2\nCommon x 14\n*Same contents for any deck type."
    )
    assert d.lead[0] == "Simultaneous release of 4 different Starter Decks!"
    assert d.pictures[0] == "https://en.onepiece-cardgame.com/images/products/decks/st01-04/mv_01.jpg?v3"
    assert "https://en.onepiece-cardgame.com/images/products/decks/st01-04/ST04-017.png?v2" in d.pictures
    assert not any("img_thumbnail" in p or "bnr" in p or "/common/" in p for p in d.pictures)  # other products, banners
    assert "*Same contents for any deck type." not in d.notes  # already part of a fact


def test_a_short_page_gives_what_it_has(fixture_html):
    d = parse_product_page(fixture_html("product_page_short.html"), "https://en.onepiece-cardgame.com/products/x.html")
    assert d.lead == ("Available at BANDAI CARD GAMES Fest 26-27!",)
    assert d.facts == (("MSRP", "USD $10.00"), ("Contents", "1 set: 70 sleeves"))
    assert len(d.pictures) == 1


def test_a_page_without_anything_known_is_empty_not_an_error():
    assert parse_product_page("<html><main><p>soon</p></main></html>", OP18_PAGE) == ProductDetails()


@respx.mock
def test_fetch_details_reads_the_product_page(site, fixture_html):
    respx.get(OP18_PAGE).respond(200, text=fixture_html("product_page.html"))
    assert site.fetch_details(OP18_PAGE).facts[1] == ("MSRP", "USD $4.99 per pack")


@respx.mock
def test_an_unreachable_product_page_is_a_source_error(site):
    respx.get(OP18_PAGE).respond(404)
    with pytest.raises(SourceError):
        site.fetch_details(OP18_PAGE)


def test_facts_with_an_empty_label_or_value_are_left_out():
    page = (
        '<main><section class="detailColStatus">'
        "<dl><dt> </dt><dd>Orphan value</dd><dt>Empty</dt><dd>・ </dd><dt>MSRP</dt><dd>USD $4.99</dd></dl>"
        "</section></main>"
    )
    assert parse_product_page(page, OP18_PAGE).facts == (("MSRP", "USD $4.99"),)


@respx.mock
def test_the_pages_after_the_first_are_read_side_by_side(site, fixture_html):
    """They were read one at a time, eighteen requests in a row; the order of the products is still the site's."""
    three_pages = fixture_html("products.html").replace('class="pageMax">18<', 'class="pageMax">3<')
    together = threading.Barrier(2)

    def page(request):
        together.wait(timeout=5)  # fails unless pages 2 and 3 are asked for at the same time
        last = request.url.params["page"] == "3"
        return httpx.Response(200, text=fixture_html("products_last.html") if last else three_pages)

    respx.get(PRODUCTS_URL, params__contains={"page": "2"}).mock(side_effect=page)
    respx.get(PRODUCTS_URL, params__contains={"page": "3"}).mock(side_effect=page)
    respx.get(PRODUCTS_URL).respond(200, text=three_pages)
    products = site.fetch_products()
    assert len(products) == 2 * 12 + 4 and products[-1].title == "Playmat and Card Case set -25th Edition-"
