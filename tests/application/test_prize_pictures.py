#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:50:18.893003
Revised: 2026/10/09 18:29:37.720994

``PrizePictures``: local copies of prize pictures.
"""

import threading

from tests.fakes import PICTURES, regional

ALL_URLS = [url for picture in PICTURES for url in picture.urls]


def seed(w):
    from tests.fakes import page

    w.source.pages = [page()]
    w.source.regionals = {regional().page_url: [regional()]}
    w.check.run()


def test_fill_missing_saves_every_picture_once(wired):
    seed(wired)
    assert wired.pictures.fill_missing(threading.Event()) == len(ALL_URLS)
    assert wired.pictures.fill_missing(threading.Event()) == 0
    assert wired.picture_files.downloads == ALL_URLS


def test_failed_download_is_skipped_and_retried_next_time(wired):
    seed(wired)
    wired.picture_files.broken = {ALL_URLS[0]}
    assert wired.pictures.fill_missing(threading.Event()) == len(ALL_URLS) - 1
    wired.picture_files.broken = set()
    assert wired.pictures.fill_missing(threading.Event()) == 1


def test_fill_missing_honours_stop(wired):
    seed(wired)
    stop = threading.Event()
    stop.set()
    assert wired.pictures.fill_missing(stop) == 0 and wired.picture_files.downloads == []


def test_image_is_the_saved_copy_else_the_url(wired):
    seed(wired)
    url = ALL_URLS[0]
    assert wired.pictures.image(url) == url
    wired.pictures.fill_missing(threading.Event())
    assert wired.pictures.image(url) == wired.picture_files.local_path(url) != url


def test_nothing_to_save_without_prizes(wired):
    assert wired.pictures.fill_missing(threading.Event()) == 0


def test_background_lookups_save_prize_pictures(wired):
    seed(wired)
    wired.scheduler._start_lookups()
    wired.scheduler._lookup_thread.join(timeout=5)
    assert all(wired.picture_files.has(url) for url in ALL_URLS)
