#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:50:18.893003
Revised: 2026/11/01 17:05:21.334365

``PrizePictures``: local copies of prize pictures.
"""

import threading

import pytest

from bounty_board.application.saved_pictures import DOWNLOADS_AT_ONCE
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
    assert sorted(wired.picture_files.downloads) == sorted(ALL_URLS)  # side by side: each once, in any order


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


def test_pictures_are_downloaded_side_by_side(wired, monkeypatch):
    seed(wired)
    barrier, download = threading.Barrier(len(ALL_URLS)), wired.picture_files.download

    def waiting(url):
        barrier.wait(timeout=5)  # one download after the other would break the barrier
        download(url)

    monkeypatch.setattr(wired.picture_files, "download", waiting)
    assert len(ALL_URLS) <= DOWNLOADS_AT_ONCE
    assert wired.pictures.fill_missing(threading.Event()) == len(ALL_URLS)


def test_an_unexpected_download_failure_is_raised_after_the_others_are_saved(wired, monkeypatch):
    seed(wired)
    download = wired.picture_files.download

    def exploding(url):
        if url == ALL_URLS[0]:
            raise RuntimeError("bug")
        download(url)

    monkeypatch.setattr(wired.picture_files, "download", exploding)
    with pytest.raises(RuntimeError, match="bug"):
        wired.pictures.fill_missing(threading.Event())
    assert sorted(wired.picture_files.saved) == sorted(ALL_URLS[1:])


@pytest.mark.regression
def test_failed_downloads_finished_before_a_stop_are_not_called_interrupted(wired, caplog):
    """A stop set once every download had run (some failing) was logged as downloads interrupted."""
    seed(wired)
    wired.picture_files.broken = {ALL_URLS[0]}
    stop = threading.Event()
    download = wired.picture_files.download

    def then_stop(url):
        try:
            download(url)
        finally:
            if len(wired.picture_files.downloads) == len(ALL_URLS):
                stop.set()

    wired.picture_files.download = then_stop
    with caplog.at_level("INFO", logger="bounty_board.application.saved_pictures"):
        assert wired.pictures.fill_missing(stop) == len(ALL_URLS) - 1
    assert "interrupted" not in caplog.text


def test_a_stop_mid_way_is_logged_as_interrupted(wired, monkeypatch, caplog):
    seed(wired)
    monkeypatch.setattr("bounty_board.application.saved_pictures.DOWNLOADS_AT_ONCE", 1)
    stop = threading.Event()
    download = wired.picture_files.download

    def stop_after_first(url):
        download(url)
        stop.set()

    wired.picture_files.download = stop_after_first
    with caplog.at_level("INFO", logger="bounty_board.application.saved_pictures"):
        assert wired.pictures.fill_missing(stop) == 1
    assert "prize picture downloads interrupted after 1" in caplog.text
