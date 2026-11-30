#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 15:48:11.728485
Revised: 2026/11/15 00:18:14.268850

``fan_out``: work side by side on a bounded pool, outcomes in the items' order, each failure kept with its item,
and ``stop`` honoured.
"""

import threading
import time

import pytest
from hypothesis import given, settings
from hypothesis import strategies as st

from bounty_board.application.fan_out import fan_out


def test_nothing_to_do_yields_nothing():
    assert list(fan_out([], lambda item: item, 4, "t")) == []


def test_the_items_really_run_at_once():
    """Each item waits for all the others: one after another, the barrier would break."""
    barrier = threading.Barrier(4)
    outcomes = list(fan_out(range(4), lambda item: barrier.wait(timeout=5), 4, "t"))
    assert [o.error for o in outcomes] == [None] * 4


def test_outcomes_keep_the_items_order_whatever_finishes_first():
    done = [threading.Event() for _ in range(4)]
    finished: list[int] = []

    def work(item):
        if item == 0:  # the first item ends last, for certain: it waits for every other one
            assert all(other.wait(5) for other in done[1:])
        finished.append(item)
        done[item].set()
        return item * 10

    outcomes = list(fan_out(range(4), work, 4, "t"))
    assert finished[-1] == 0
    assert [(o.item, o.value) for o in outcomes] == [(0, 0), (1, 10), (2, 20), (3, 30)]


def test_no_more_than_the_given_workers_run_at_once():
    lock, running, most = threading.Lock(), [0], [0]
    together = threading.Barrier(3)  # three must be running at once to get past it: no fewer

    def work(_item):
        with lock:
            running[0] += 1
            most[0] = max(most[0], running[0])
        together.wait(timeout=5)
        with lock:
            running[0] -= 1

    outcomes = list(fan_out(range(12), work, 3, "t"))
    assert [o.error for o in outcomes] == [None] * 12 and most[0] == 3  # and no more


def test_a_failure_stays_with_its_item_and_the_others_still_run():
    def work(item):
        if item == 1:
            raise ValueError("page gone")
        return item

    outcomes = list(fan_out(range(3), work, 3, "t"))
    assert [o.value for o in outcomes] == [0, None, 2]
    assert isinstance(outcomes[1].error, ValueError)
    with pytest.raises(ValueError, match="page gone"):
        outcomes[1].result()
    assert outcomes[2].result() == 2


def test_stop_set_before_the_start_runs_nothing():
    stop, ran = threading.Event(), []
    stop.set()
    assert list(fan_out(range(5), ran.append, 2, "t", stop)) == [] and ran == []


def test_stop_skips_the_items_not_yet_started(caplog):
    stop, ran = threading.Event(), []

    def work(item):
        ran.append(item)
        if item == 0:
            stop.set()
        return item

    caplog.set_level("DEBUG", logger="bounty_board.application.fan_out")
    outcomes = list(fan_out(range(20), work, 1, "t", stop))
    assert [o.item for o in outcomes] == [0] and ran == [0]
    assert "t: stopped with 1 of 20 item(s) done" in caplog.text


def test_worker_threads_carry_the_name():
    [outcome] = fan_out(["x"], lambda _item: threading.current_thread().name, 2, "ticket-page")
    assert outcome.value.startswith("ticket-page")


@settings(max_examples=40, deadline=None)
@given(
    st.lists(st.tuples(st.integers(0, 3), st.booleans()), max_size=12),
    st.integers(1, 6),
)
def test_every_item_comes_back_once_in_order_with_its_own_value_or_failure(items, workers):
    def work(item):
        delay, fails = items[item]
        time.sleep(delay / 1000)
        if fails:
            raise RuntimeError(item)
        return -item

    outcomes = list(fan_out(range(len(items)), work, workers, "t"))
    assert [o.item for o in outcomes] == list(range(len(items)))
    for o in outcomes:
        assert (o.error is not None) == items[o.item][1]
        assert o.value == (None if items[o.item][1] else -o.item)
