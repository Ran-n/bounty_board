#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 23:21:24.175468
Revised: 2026/11/15 00:18:10.730450

``SettingsWriter``: the background writer of the settings file. Bursts collapse into one write of the newest state,
writes keep their order, a failed write is reported and the next one still goes out, and closing writes what is
pending and gives up on a writer that hangs.
"""

import logging
import threading

import pytest

from bounty_board.adapters.settings_json import WRITER_THREAD, JsonSettingsRepository, SettingsWriter
from bounty_board.domain.preferences import Settings

LOGGER = "bounty_board.adapters.settings_json"
WAIT = 5.0
"""Seconds a test waits for the writer thread: generous, since a passing test never comes near it."""


class Recorder:
    """A write function that records what it was given, optionally held until released."""

    def __init__(self, hold: bool = False, fail: Exception | None = None) -> None:
        self.written: list[Settings] = []
        self.threads: list[str] = []
        self.fail = fail
        self.gate = threading.Event()
        if not hold:
            self.gate.set()
        self.started = threading.Event()

    def __call__(self, settings: Settings) -> None:
        self.threads.append(threading.current_thread().name)
        self.started.set()
        self.gate.wait(WAIT)
        self.written.append(settings)
        if self.fail is not None:
            raise self.fail


def _writer(recorder: Recorder) -> tuple[SettingsWriter, list[Exception]]:
    failures: list[Exception] = []
    return SettingsWriter(recorder, failures.append), failures


def test_a_burst_while_a_write_waits_is_one_write_of_the_newest_state():
    """Filter clicks come faster than the disk: the writes that were overtaken are never made."""
    rec = Recorder(hold=True)
    writer, _ = _writer(rec)
    first, *burst = [Settings() for _ in range(5)]
    writer.submit(first)
    assert rec.started.wait(WAIT)
    for s in burst:
        writer.submit(s)
    rec.gate.set()
    assert writer.flush(WAIT)
    assert rec.written == [first, burst[-1]]
    writer.close()


def test_writes_keep_the_order_they_were_made_in():
    rec = Recorder()
    writer, _ = _writer(rec)
    made = [Settings() for _ in range(3)]
    for s in made:
        writer.submit(s)
        assert writer.flush(WAIT)
    assert rec.written == made
    writer.close()


def test_every_write_happens_on_the_writer_thread():
    rec = Recorder()
    writer, _ = _writer(rec)
    writer.submit(Settings())
    assert writer.flush(WAIT)
    assert rec.threads == [WRITER_THREAD]
    writer.close()


def test_a_failed_write_is_reported_and_the_next_one_still_goes_out(caplog):
    error = PermissionError(5, "Access is denied")
    rec = Recorder(fail=error)
    writer, failures = _writer(rec)
    with caplog.at_level(logging.ERROR, logger=LOGGER):
        writer.submit(Settings())
        assert writer.flush(WAIT)
    assert failures == [error] and "could not save the settings" in caplog.text
    rec.fail = None
    writer.submit(Settings())
    assert writer.flush(WAIT)
    assert len(rec.written) == 2
    writer.close()


def test_a_bug_while_writing_is_logged_in_full_and_reported(caplog):
    bug = ValueError("not a file error")
    writer, failures = _writer(Recorder(fail=bug))
    with caplog.at_level(logging.ERROR, logger=LOGGER):
        writer.submit(Settings())
        assert writer.flush(WAIT)
    assert failures == [bug]
    [record] = caplog.records
    assert record.exc_info is not None
    writer.close()


def test_flush_says_no_when_a_write_is_still_held():
    rec = Recorder(hold=True)
    writer, _ = _writer(rec)
    writer.submit(Settings())
    assert rec.started.wait(WAIT)
    assert writer.flush(0.01) is False
    rec.gate.set()
    assert writer.flush(WAIT)
    writer.close()


def test_close_writes_what_is_pending_and_stops_the_thread(caplog):
    rec = Recorder(hold=True)
    writer, _ = _writer(rec)
    writer.submit(Settings())
    assert rec.started.wait(WAIT)
    latest = Settings()
    writer.submit(latest)
    rec.gate.set()
    with caplog.at_level(logging.ERROR, logger=LOGGER):
        writer.close(WAIT)
    assert rec.written[-1] is latest
    assert "did not finish" not in caplog.text


def test_a_change_after_close_is_written_on_the_calling_thread(caplog):
    rec = Recorder()
    writer, _ = _writer(rec)
    writer.close(WAIT)
    late = Settings()
    with caplog.at_level(logging.WARNING, logger=LOGGER):
        writer.submit(late)
    assert rec.written == [late] and rec.threads == [threading.current_thread().name]
    assert "after the writer closed" in caplog.text


def test_a_writer_that_hangs_at_close_is_logged_not_waited_for(caplog):
    rec = Recorder(hold=True)
    writer, _ = _writer(rec)
    writer.submit(Settings())
    assert rec.started.wait(WAIT)
    with caplog.at_level(logging.ERROR, logger=LOGGER):
        writer.close(0.05)
    assert "did not finish" in caplog.text
    rec.gate.set()  # let the stuck thread end so the test leaves no thread behind
    assert writer.flush(WAIT)


@pytest.mark.regression
def test_settings_are_never_written_on_the_thread_that_changed_them(tmp_path, monkeypatch):
    """Used to be: every change wrote the settings file on the caller's thread, the window's event loop for a
    click, so a slow disk or a virus scan froze the window. The write now happens on the writer's thread."""
    threads: list[str] = []
    real_write = JsonSettingsRepository._write

    def recording_write(self, settings):
        threads.append(threading.current_thread().name)
        real_write(self, settings)

    monkeypatch.setattr(JsonSettingsRepository, "_write", recording_write)
    repo = JsonSettingsRepository(tmp_path / "settings.json")
    repo.update(lambda s: setattr(s, "theme", "nord"))
    assert repo.flush(WAIT)
    repo.close()
    assert threads == [WRITER_THREAD]
