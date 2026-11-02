#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:22.487362
Revised: 2026/11/02 08:41:13.652643

``SingleInstance``: a failing show callback, and the .port file's life.
"""

import logging
import threading
from pathlib import Path

import pytest

from bounty_board.adapters.windows.single_instance import SingleInstance


@pytest.mark.regression
def test_a_failing_show_does_not_end_the_listener(tmp_path, caplog):
    """on_show raising killed the listener thread while the socket stayed open: later launches showed nothing."""
    first, second = SingleInstance(tmp_path / "f.lock"), SingleInstance(tmp_path / "f.lock")
    calls = []
    first_done, second_done = threading.Event(), threading.Event()

    def on_show():
        calls.append(1)
        if len(calls) == 1:
            first_done.set()
            raise RuntimeError("window gone")
        second_done.set()

    assert first.acquire()
    first.listen(on_show)
    try:
        with caplog.at_level(logging.ERROR, logger="bounty_board.adapters.windows.single_instance"):
            assert second.ask_existing_to_show()
            assert first_done.wait(3)
            assert second.ask_existing_to_show()
            assert second_done.wait(3)
    finally:
        first.release()
    [record] = caplog.records
    assert record.levelno == logging.ERROR and record.exc_info is not None


def test_release_deletes_its_own_port_file(tmp_path):
    instance = SingleInstance(tmp_path / "p.lock")
    assert instance.acquire()
    instance.listen(lambda: None)
    assert (tmp_path / "p.port").exists()
    instance.release()
    assert not (tmp_path / "p.port").exists()


@pytest.mark.regression
def test_release_keeps_a_port_file_that_is_no_longer_its_own(tmp_path):
    """The .port file used to stay behind pointing at a dead port; one a newer instance wrote must survive."""
    instance = SingleInstance(tmp_path / "q.lock")
    assert instance.acquire()
    instance.listen(lambda: None)
    (tmp_path / "q.port").write_text("1", encoding="ascii")  # another instance's
    instance.release()
    assert (tmp_path / "q.port").read_text(encoding="ascii") == "1"


def test_release_without_its_port_file_is_fine(tmp_path):
    instance = SingleInstance(tmp_path / "r.lock")
    assert instance.acquire()
    instance.listen(lambda: None)
    (tmp_path / "r.port").unlink()
    instance.release()


@pytest.mark.regression
def test_release_logs_a_port_file_it_cannot_read_or_delete(tmp_path, monkeypatch, caplog):
    instance = SingleInstance(tmp_path / "s.lock")
    assert instance.acquire()
    instance.listen(lambda: None)

    def locked(self, *args, **kwargs):
        raise PermissionError("in use")

    monkeypatch.setattr(Path, "read_text", locked)
    with caplog.at_level(logging.WARNING, "bounty_board.adapters.windows.single_instance"):
        instance.release()
    [record] = [r for r in caplog.records if r.levelno == logging.WARNING]
    assert "could not remove the port file" in record.getMessage() and "in use" in record.getMessage()
    assert (tmp_path / "s.port").exists()  # left behind, but release still finished
