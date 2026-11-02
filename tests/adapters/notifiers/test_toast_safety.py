#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:21.163405
Revised: 2026/11/02 08:41:12.380640

Toast: links, XML-invalid characters, PowerShell's path and output decoding.
"""

import logging
import os
import sys
from unittest.mock import MagicMock

import pytest

from bounty_board.adapters.notifiers.toast import ToastNotifier, powershell_path, toast_xml
from bounty_board.application.ports.notify import Message
from bounty_board.domain.preferences import Settings

LOGGER = "bounty_board.adapters.notifiers.toast"


@pytest.mark.regression
def test_control_characters_are_stripped_from_the_toast_xml():
    """html.escape leaves control characters in, and XML 1.0 refuses them: LoadXml failed the whole toast."""
    xml = toast_xml(Message("Ti\x00tle\x0b\ufffe", ("li\x1fne",), "b", "https://x.test/a\x08"))
    assert not any(c in xml for c in "\x00\x0b\x1f\x08\ufffe")
    assert "Title" in xml and "line" in xml


def test_tabs_and_line_breaks_stay_in_the_toast_xml():
    assert "a\tb\nc" in toast_xml(Message("t", ("a\tb\nc",), "b", ""))


@pytest.mark.regression
@pytest.mark.parametrize("link", ["file:///C:/Windows/win.ini", "ms-msdt:/id", "-x", "https://", "javascript:alert(1)"])
def test_a_toast_link_that_is_not_http_is_left_out(link, caplog):
    """launch=<link> handed any scheme to Windows when the toast was clicked."""
    with caplog.at_level(logging.WARNING, logger=LOGGER):
        xml = toast_xml(Message("t", ("l",), "b", link))
    assert "launch=" not in xml and link not in caplog.text
    assert [(r.name, r.levelno) for r in caplog.records] == [(LOGGER, logging.WARNING)]


def test_an_https_link_still_opens_from_the_toast():
    xml = toast_xml(Message("t", ("l",), "b", "https://x.test/a?b=1&c=2"))
    assert 'launch="https://x.test/a?b=1&amp;c=2"' in xml


@pytest.mark.regression
def test_powershell_stderr_is_decoded_leniently_and_by_absolute_path():
    """text=True decoded stderr strictly (UnicodeDecodeError escaped), and 'powershell' was looked up on PATH."""
    runner = MagicMock(return_value=MagicMock(returncode=0, stderr=""))
    ToastNotifier(runner).send(Message("t", ("l",), "b", ""), Settings())
    assert runner.call_args.kwargs["errors"] == "replace"
    if sys.platform == "win32":
        argv = runner.call_args.args[0]
        assert os.path.isabs(argv[0]) and argv[0].lower().endswith("powershell.exe")


def test_powershell_falls_back_to_the_bare_name(monkeypatch, caplog):
    monkeypatch.setenv("SYSTEMROOT", os.devnull)
    with caplog.at_level(logging.WARNING, logger=LOGGER):
        assert powershell_path() == "powershell"
    assert [r.levelno for r in caplog.records] == [logging.WARNING]


def test_powershell_missing_from_an_existing_system_folder_falls_back_to_the_bare_name(monkeypatch, tmp_path, caplog):
    monkeypatch.setenv("SYSTEMROOT", str(tmp_path))  # a folder that exists but holds no powershell.exe
    with caplog.at_level(logging.WARNING, logger=LOGGER):
        assert powershell_path() == "powershell"
    [record] = caplog.records
    assert record.levelno == logging.WARNING and "not found in the system folder" in record.getMessage()


def test_powershell_found_in_the_system_folder_is_used_by_absolute_path(monkeypatch, tmp_path, caplog):
    exe = tmp_path / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
    exe.parent.mkdir(parents=True)
    exe.write_bytes(b"")
    monkeypatch.setenv("SYSTEMROOT", str(tmp_path))
    with caplog.at_level(logging.WARNING, logger=LOGGER):
        assert powershell_path() == str(exe)
    assert not caplog.records


def test_powershell_with_no_system_folder_known_falls_back_to_the_bare_name(monkeypatch, caplog):
    monkeypatch.delenv("SYSTEMROOT", raising=False)
    with caplog.at_level(logging.WARNING, logger=LOGGER):
        assert powershell_path() == "powershell"
    [record] = caplog.records
    assert record.levelno == logging.WARNING and "relying on PATH" in record.getMessage()
