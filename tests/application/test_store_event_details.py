#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 12:51:49.498781
Revised: 2026/11/02 08:41:08.439217

Reading a store event's TCG+ page: kept a few minutes, read again on
request, and what was read before survives a failed read.
"""

import datetime as dt
import logging
import threading

import pytest

from bounty_board.application.ports.site import SourceError
from bounty_board.application.store_event_details import FRESH_FOR, StoreEventPages
from tests.fakes import START, FakeClock, FakeStoreEventDetails, store_event_details


@pytest.fixture
def source():
    fake = FakeStoreEventDetails()
    fake.pages = {101: store_event_details(101, applicants=5)}
    return fake


@pytest.fixture
def clock():
    return FakeClock(START)


@pytest.fixture
def pages(source, clock):
    return StoreEventPages(source, clock)


def test_read_stamps_when_and_remembers(pages, source):
    assert pages.last_read(101) is None
    d = pages.read(101)
    assert d.applicants == 5 and d.read_at == START
    assert pages.last_read(101) == d
    assert source.reads == [101]


def test_read_again_within_fresh_for_costs_no_request(pages, source, clock):
    pages.read(101)
    clock.now = START + FRESH_FOR - dt.timedelta(seconds=1)
    assert pages.read(101).read_at == START
    assert source.reads == [101]


def test_read_after_fresh_for_asks_tcg_plus_again(pages, source, clock):
    pages.read(101)
    source.pages[101] = store_event_details(101, applicants=9)
    clock.now = START + FRESH_FOR
    d = pages.read(101)
    assert d.applicants == 9 and d.read_at == clock.now
    assert source.reads == [101, 101]


def test_fresh_read_skips_what_was_kept(pages, source):
    pages.read(101)
    pages.read(101, fresh=True)
    assert source.reads == [101, 101]


def test_failed_read_raises_and_keeps_what_was_read(pages, source, clock):
    first = pages.read(101)
    source.pages[101] = SourceError("TCG+ down")
    with pytest.raises(SourceError, match="TCG\\+ down"):
        pages.read(101, fresh=True)
    assert pages.last_read(101) == first


def test_unknown_event_raises_and_keeps_nothing(pages):
    with pytest.raises(SourceError):
        pages.read(7)
    assert pages.last_read(7) is None


def test_reads_are_logged(pages, caplog):
    with caplog.at_level(logging.INFO, "bounty_board.application.store_event_details"):
        pages.read(101)
    assert any("read TCG+ event 101: 5 entered" in r.message for r in caplog.records)


class _Slow(FakeStoreEventDetails):
    """A source whose read waits for ``release``, so several callers arrive while it is under way."""

    def __init__(self) -> None:
        super().__init__()
        self.started = threading.Event()
        self.release = threading.Event()

    def details(self, event_id):
        self.started.set()
        assert self.release.wait(5)
        return super().details(event_id)


def _readers(pages, count):
    """``count`` threads reading event 101; returns their results (value or exception) once started."""
    results = [None] * count

    def read(i):
        try:
            results[i] = pages.read(101)
        except Exception as ex:
            results[i] = ex

    threads = [threading.Thread(target=read, args=(i,)) for i in range(count)]
    for thread in threads:
        thread.start()
    return threads, results


@pytest.mark.regression
def test_two_opens_of_one_event_read_tcg_plus_once(clock):
    """Two concurrent opens of the same event both asked TCG+, so the page was read twice."""
    source = _Slow()
    source.pages = {101: store_event_details(101, applicants=5)}
    pages = StoreEventPages(source, clock)
    threads, results = _readers(pages, 3)
    assert source.started.wait(5)
    threading.Event().wait(0.2)  # the others have reached the read under way
    source.release.set()
    for thread in threads:
        thread.join(5)
    assert source.reads == [101]
    assert all(r.applicants == 5 for r in results) and results[0] == results[1] == results[2]


def test_a_failed_shared_read_reaches_every_caller_and_is_not_kept(clock):
    source = _Slow()
    source.pages = {101: SourceError("TCG+ down")}
    pages = StoreEventPages(source, clock)
    threads, results = _readers(pages, 2)
    assert source.started.wait(5)
    threading.Event().wait(0.2)
    source.release.set()
    for thread in threads:
        thread.join(5)
    assert source.reads == [101] and all(isinstance(r, SourceError) for r in results)
    assert pages.last_read(101) is None and pages._inflight == {}
    source.pages[101] = store_event_details(101, applicants=2)  # not cached as a failure: the next open reads again
    assert pages.read(101).applicants == 2
