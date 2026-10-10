#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 18:29:35.947380
Revised: 2026/10/09 18:29:35.947380

``ProductPictures``: local copies of the list's pictures and of the pictures
on product pages read this session.
"""

import threading

from bounty_board.domain.products import ProductDetails
from tests.fakes import product

EB05 = product(link="https://example.test/products/eb05.html", title="EB-05", release_date=None)
PAGE_PICTURES = ("https://img.test/box.webp", "https://img.test/cards.webp")


def listed(w, *products):
    w.product_source.result = list(products)
    w.products.update()


def test_every_listed_picture_is_saved_once(wired):
    listed(wired, product(), EB05)
    files = wired.product_picture_files
    assert wired.product_pictures.fill_missing(threading.Event()) == 1  # both share the fake's picture URL
    assert files.downloads == [product().image]
    assert wired.product_pictures.fill_missing(threading.Event()) == 0  # already saved
    assert files.downloads == [product().image]


def test_pictures_of_pages_read_this_session_are_saved_too(wired):
    listed(wired, product())
    wired.product_source.details[product().link] = ProductDetails(pictures=PAGE_PICTURES)
    wired.products.details(product().link)
    wired.product_pictures.fill_missing(threading.Event())
    assert set(wired.product_picture_files.saved) == {product().image, *PAGE_PICTURES}


def test_a_broken_picture_is_skipped_and_tried_again_later(wired):
    listed(wired, product())
    wired.product_picture_files.broken = {product().image}
    assert wired.product_pictures.fill_missing(threading.Event()) == 0
    wired.product_picture_files.broken = set()
    assert wired.product_pictures.fill_missing(threading.Event()) == 1


def test_downloads_stop_when_told(wired):
    stop = threading.Event()
    stop.set()
    assert wired.product_pictures.save(PAGE_PICTURES, stop) == 0
    assert wired.product_picture_files.downloads == []


def test_the_saved_copy_is_shown_once_there_is_one(wired):
    url = PAGE_PICTURES[0]
    assert wired.product_pictures.image(url) == url and not wired.product_pictures.has(url)
    wired.product_pictures.save([url])
    saved = wired.product_picture_files.local_path(url)
    assert wired.product_pictures.image(url) == saved != url and wired.product_pictures.has(url)


def test_product_pictures_are_a_background_lookup_after_checks(wired):
    listed(wired, product())
    wired.scheduler._start_lookups()
    wired.scheduler._lookup_thread.join(timeout=5)
    assert wired.product_picture_files.downloads == [product().image]
