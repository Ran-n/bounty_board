#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:44.119905
Revised: 2026/11/15 00:18:20.293759

The Products tab: category chips, the order and "Upcoming only" change the
list and are saved; a card opens the product's page (remembered) with its
picture, a click on the big one enlarges it in place, and ‹ › or the arrow keys go round its pictures; "Check products"
reads the product list again.
"""

import pytest

from tests.desktop.app_data import wait_until
from tests.desktop.board import Products, changed, go, is_back_picture, is_product_picture, rest
from tests.desktop.window import ENTER, LEFT

pytestmark = pytest.mark.desktop


@pytest.fixture
def tab(idle):
    go(idle, "products")
    return idle


def _filters(data) -> dict:
    return data.view()["products"]


def test_the_pictures_saved_for_each_product_are_shown(tab):
    assert tab.shot(settle=0).count(tab.box(*Products.LIST), is_product_picture) > 5000


def test_a_category_chip_hides_its_products_and_is_saved(tab, data):
    before = tab.shot(settle=0)
    tab.click(*Products.DECKS)
    wait_until(lambda: "decks" not in (_filters(data)["categories"] or ["decks"]), "decks left out and saved")
    assert changed(tab, before, tab.shot(settle=0.3), Products.LIST) > 5, "the list did not change"
    tab.click(*Products.DECKS)
    wait_until(lambda: "decks" in (_filters(data)["categories"] or ["decks"]), "decks back and saved")


def test_the_order_and_upcoming_only_are_saved(tab, data):
    order = _filters(data)["order"]
    tab.click(*Products.ORDER)
    wait_until(lambda: _filters(data)["order"] != order, "the new order saved")
    tab.click(*Products.ORDER)
    wait_until(lambda: _filters(data)["order"] == order, "the first order back")

    tab.click(*Products.UPCOMING)
    wait_until(lambda: _filters(data)["upcoming_only"], "upcoming_only saved as on")
    tab.click(*Products.UPCOMING)
    wait_until(lambda: not _filters(data)["upcoming_only"], "upcoming_only saved as off")


def test_the_search_is_saved(tab, data):
    tab.click(*Products.SEARCH)
    tab.type("deck")
    tab.press(ENTER)
    wait_until(lambda: _filters(data)["query"] == "deck", "the search saved")
    tab.click(*Products.SEARCH)  # Enter submitted the search and took the focus away
    tab.clear_field()
    tab.press(ENTER)
    wait_until(lambda: _filters(data)["query"] == "", "the cleared search saved")


def test_a_card_opens_the_products_page_and_back_returns(tab, data):
    starter = data.value("SELECT id FROM product WHERE title LIKE 'STARTER DECK%'")
    listed = tab.shot(settle=0)
    tab.click(*Products.FIRST_CARD)
    wait_until(lambda: _filters(data)["open_product"] == starter, "the starter deck saved as the open product")
    page = tab.shot(settle=0.8)
    assert changed(tab, listed, page, Products.LIST) > 5, "the product page did not open"
    assert page.count(tab.box(*Products.LIST), is_product_picture) > 5000, "no picture on the product page"

    tab.click(*Products.PAGE_BACK)
    wait_until(lambda: _filters(data)["open_product"] is None, "back to the list, saved")


def _shows(tab, colour_of, what: str) -> None:
    """Wait for the big picture to be mostly ``what``. The test world's picture addresses lead nowhere, so a
    picture shows only from its saved copy: the page's second one is saved a moment after the page is read,
    and shown from the next redraw on."""
    wait_until(
        lambda: tab.shot(settle=0.3).count(tab.box(*Products.BIG_PICTURE), colour_of) > 5000,
        f"the big picture to show {what}",
    )


def test_next_and_the_arrow_keys_go_round_the_pictures(tab, data):
    starter = data.value("SELECT id FROM product WHERE title LIKE 'STARTER DECK%'")
    tab.click(*Products.FIRST_CARD)
    wait_until(lambda: _filters(data)["open_product"] == starter, "the starter deck opened")
    try:
        saved = data.home / "product_pictures"
        wait_until(lambda: len(list(saved.iterdir())) >= 2, "the page's second picture saved")
        tab.click(*Products.PICTURE_NEXT)
        rest(tab)
        _shows(tab, is_back_picture, "the second picture")
        wait_until(lambda: _filters(data)["picked_picture"].endswith("st30-back.webp"), "the picture shown saved")

        tab.press(LEFT)
        _shows(tab, is_product_picture, "the first picture again")
        tab.press(LEFT)
        _shows(tab, is_back_picture, "the last picture, going round")
        tab.click(*Products.PICTURE_PREVIOUS)
        rest(tab)
        _shows(tab, is_product_picture, "the first picture")
    finally:
        tab.click(*Products.PAGE_BACK)
        wait_until(lambda: _filters(data)["open_product"] is None, "back to the list")
    assert not data.errors()


def test_the_big_picture_enlarges_in_place_and_gets_small_again(tab, data):
    """A click on the big picture enlarges it on the same product page, full width, and a second click makes it
    small again: no window of its own, nothing leaves the page."""
    starter = data.value("SELECT id FROM product WHERE title LIKE 'STARTER DECK%'")
    tab.click(*Products.FIRST_CARD)
    wait_until(lambda: _filters(data)["open_product"] == starter, "the starter deck opened")
    try:
        small = tab.shot(settle=0.8)
        tab.click(*Products.BIG_PICTURE_CENTRE)
        enlarged = tab.shot(settle=0.8)
        assert changed(tab, small, enlarged, Products.LIST) > 5, "the picture did not enlarge"
        pictured = tab.box(*Products.LIST)
        assert enlarged.count(pictured, is_product_picture) > 1.5 * small.count(pictured, is_product_picture), (
            "the enlarged picture is no bigger"
        )
        assert _filters(data)["open_product"] == starter, "the product page was left"
        tab.click(*Products.BIG_PICTURE_CENTRE)
        back = tab.shot(settle=0.8)
        assert changed(tab, enlarged, back, Products.LIST) > 5, "the picture did not get small again"
    finally:
        tab.click(*Products.PAGE_BACK)
        wait_until(lambda: _filters(data)["open_product"] is None, "back to the list")
    assert not data.errors()


def test_check_products_reads_the_list_again(tab, data):
    reads = data.log().count("products: 3 listed")
    tab.click(*Products.CHECK)
    wait_until(lambda: data.log().count("products: 3 listed") > reads, "the product list read again")
