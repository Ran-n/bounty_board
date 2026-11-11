#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/11 16:55:35.149361
Revised: 2026/11/11 17:09:35.795684

The Flet-built app (``adapters.windows.packaged``): told apart by the executable
beside the bundled Python, its version read from that executable's version
resource when there is no package metadata, and the start-at-logon flag taken
out of the environment once read.
"""

import importlib.metadata
import shutil
import sys
from pathlib import Path

import pytest

from bounty_board.adapters.windows import packaged


def missing_metadata(monkeypatch) -> None:
    def missing(name):
        raise importlib.metadata.PackageNotFoundError(name)

    monkeypatch.setattr(importlib.metadata, "version", missing)


def test_from_source_there_is_no_host_executable():
    assert packaged.host_executable() is None


def test_the_executable_beside_the_bundled_python_is_the_host(tmp_path, monkeypatch):
    (tmp_path / "bounty-board.exe").write_bytes(b"")
    assert packaged.host_executable(tmp_path) == tmp_path / "bounty-board.exe"
    monkeypatch.setattr(sys, "base_prefix", str(tmp_path))
    assert packaged.host_executable() == tmp_path / "bounty-board.exe"
    assert packaged.python_launcher(tmp_path / "bounty-board.exe") == tmp_path / "pythonw.exe"


def test_a_folder_named_like_the_executable_is_not_one(tmp_path):
    (tmp_path / "bounty-board.exe").mkdir()
    assert packaged.host_executable(tmp_path) is None


def test_the_installed_version_comes_first(tmp_path):
    (tmp_path / "bounty-board.exe").write_bytes(b"")
    assert packaged.app_version(tmp_path) == importlib.metadata.version("bounty-board")


@pytest.mark.regression
def test_without_metadata_the_built_executable_gives_the_version(tmp_path, monkeypatch):
    """The packaged 0.16.0 told the licence server and its log it was version "unknown"."""
    shutil.copy(Path(sys.base_prefix) / "python.exe", tmp_path / "bounty-board.exe")  # any exe with a version
    missing_metadata(monkeypatch)
    major, minor = sys.version_info[:2]
    assert packaged.app_version(tmp_path).startswith(f"{major}.{minor}.")


def test_without_metadata_or_executable_there_is_no_version(tmp_path, monkeypatch):
    missing_metadata(monkeypatch)
    assert packaged.app_version(tmp_path) is None


def test_a_file_version_is_three_numbers():
    major, minor = sys.version_info[:2]
    version = packaged.file_version(Path(sys.base_prefix) / "python.exe")
    assert version.startswith(f"{major}.{minor}.") and len(version.split(".")) == 3


def test_a_file_without_a_version_resource_says_so(tmp_path, caplog):
    plain = tmp_path / "notes.txt"
    plain.write_text("no resources here")
    with caplog.at_level("WARNING", logger="bounty_board.adapters.windows.packaged"):
        assert packaged.file_version(plain) is None
    assert "notes.txt has no version resource" in caplog.text


def test_a_version_resource_that_cant_be_read_is_reported(tmp_path, monkeypatch, caplog):
    real = packaged.ctypes.WinDLL

    class Unreadable:
        def __init__(self, *args, **kwargs):
            self._dll = real(*args, **kwargs)
            self.GetFileVersionInfoSizeW = self._dll.GetFileVersionInfoSizeW
            self.GetFileVersionInfoW = lambda *a: 0
            self.VerQueryValueW = self._dll.VerQueryValueW

    monkeypatch.setattr(packaged.ctypes, "WinDLL", Unreadable)
    with caplog.at_level("WARNING", logger="bounty_board.adapters.windows.packaged"):
        assert packaged.file_version(Path(sys.base_prefix) / "python.exe") is None
    assert "could not read the version of python.exe" in caplog.text


def test_a_version_resource_without_fixed_information_is_reported(monkeypatch, caplog):
    real = packaged.ctypes.WinDLL

    class NoFixedInfo:
        def __init__(self, *args, **kwargs):
            self._dll = real(*args, **kwargs)
            self.GetFileVersionInfoSizeW = self._dll.GetFileVersionInfoSizeW
            self.GetFileVersionInfoW = self._dll.GetFileVersionInfoW
            self.VerQueryValueW = lambda *a: 0

    monkeypatch.setattr(packaged.ctypes, "WinDLL", NoFixedInfo)
    with caplog.at_level("WARNING", logger="bounty_board.adapters.windows.packaged"):
        assert packaged.file_version(Path(sys.base_prefix) / "python.exe") is None
    assert "python.exe has no fixed version information" in caplog.text


def test_the_logon_flag_is_read_once_and_taken_out(monkeypatch):
    monkeypatch.setenv(packaged.MINIMIZED_ENV, "1")
    assert packaged.started_minimized() is True
    assert packaged.started_minimized() is False


def test_without_the_logon_flag_the_app_starts_shown(monkeypatch):
    monkeypatch.delenv(packaged.MINIMIZED_ENV, raising=False)
    assert packaged.started_minimized() is False
