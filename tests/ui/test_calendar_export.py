#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 14:35:46.013341
Revised: 2026/10/19 17:03:33.452428

Saving Regionals as an .ics file: nothing dated, the save dialog dismissed,
a file written (always with the .ics extension) and a folder that can't be
written to.
"""

import asyncio
import logging

import pytest

from bounty_board.ui import calendar_export
from bounty_board.ui.calendar_export import export_calendar
from tests.ui.conftest import SavePicker

pytestmark = pytest.mark.ui


def _export(fake_page, board, views, monkeypatch, answer):
    SavePicker.answer, SavePicker.asked = answer, []
    monkeypatch.setattr(calendar_export.ft, "FilePicker", SavePicker)
    export_calendar(fake_page, board, views, "regionals.ics")
    if fake_page.run_task.called:
        asyncio.run(fake_page.run_task.call_args.args[0]())


def _shown(fake_page) -> str:
    return fake_page.show_dialog.call_args.args[0].content.value


def test_saves_the_dated_regionals_with_the_ics_extension(fake_page, seeded, monkeypatch, tmp_path):
    views = seeded.board.regionals()
    _export(fake_page, seeded.board, views, monkeypatch, str(tmp_path / "mine.txt"))
    target = tmp_path / "mine.ics"
    assert target.read_text(encoding="utf-8").count("BEGIN:VEVENT") == len(views) == 3
    assert SavePicker.asked[0]["file_name"] == "regionals.ics"
    assert SavePicker.asked[0]["allowed_extensions"] == ["ics"]
    assert _shown(fake_page) == "Saved 3 events to mine.ics. Open it to add them to your calendar."


def test_crlf_line_ends_are_kept(fake_page, seeded, monkeypatch, tmp_path):
    """iCalendar wants CRLF; writing in text mode on Windows must not double them."""
    _export(fake_page, seeded.board, seeded.board.regionals(), monkeypatch, str(tmp_path / "c.ics"))
    raw = (tmp_path / "c.ics").read_bytes()
    assert b"\r\n" in raw and b"\r\r\n" not in raw


def test_nothing_dated_says_so_without_asking_where(fake_page, seeded, monkeypatch):
    _export(fake_page, seeded.board, [], monkeypatch, "unused")
    assert not fake_page.run_task.called and SavePicker.asked == []
    assert _shown(fake_page) == "Nothing to export: no dated tournaments in this list."


def test_a_dismissed_dialog_writes_nothing(fake_page, seeded, monkeypatch, tmp_path):
    _export(fake_page, seeded.board, seeded.board.regionals(), monkeypatch, None)
    assert not fake_page.show_dialog.called and list(tmp_path.glob("*.ics")) == []


def test_a_folder_that_cannot_be_written_shows_and_logs(fake_page, seeded, monkeypatch, tmp_path, caplog):
    with caplog.at_level(logging.ERROR, "bounty_board.ui.calendar_export"):
        _export(fake_page, seeded.board, seeded.board.regionals(), monkeypatch, str(tmp_path / "missing" / "r.ics"))
    assert _shown(fake_page).startswith("Could not save r.ics:")
    assert any("writing" in r.message for r in caplog.records)
