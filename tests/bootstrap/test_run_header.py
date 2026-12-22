#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:13.542260
Revised: 2026/12/22 19:51:44.536525

The run header each log starts with.
"""

import importlib.metadata
import logging
import platform
import tomllib
from pathlib import Path

import pytest

from bounty_board.bootstrap import run_header
from bounty_board.bootstrap.run_header import header_lines, log_run_header, shown_path


def test_header_names_version_python_flet_windows_and_data_folder(tmp_path):
    lines = header_lines(tmp_path, None)
    version = importlib.metadata.version("bounty-board")
    assert lines[0] == f"==== Bounty Board {version} started ===="
    assert lines[1].startswith(f"python {platform.python_version()} (")
    assert lines[2] == "flet " + importlib.metadata.version("flet")
    assert lines[3] == f"windows {platform.version()}"
    assert lines[4] == "run from source"
    assert lines[5] == f"data folder {shown_path(tmp_path)}"
    assert lines[6].startswith("log level ") and "LOG_LEVEL" not in lines[6]
    assert lines[7].startswith("pid ")


@pytest.mark.regression
def test_a_data_folder_under_home_is_written_from_tilde(tmp_path, monkeypatch):
    """The header gave the full path (C:/Users/<name>/...), and the diagnostics zip shared it: the user name."""
    monkeypatch.setattr(Path, "home", lambda: tmp_path)
    line = header_lines(tmp_path / "AppData" / "Local" / "bounty_board", None)[5]
    assert line == f"data folder {Path('~', 'AppData', 'Local', 'bounty_board')}" and str(tmp_path) not in line


def test_a_data_folder_elsewhere_is_written_in_full(tmp_path, monkeypatch):
    monkeypatch.setattr(Path, "home", lambda: tmp_path / "home")
    assert header_lines(tmp_path / "data", None)[5] == f"data folder {tmp_path / 'data'}"


def test_missing_package_metadata_gives_unknown_and_a_warning(tmp_path, monkeypatch, caplog):
    def missing(package):
        raise importlib.metadata.PackageNotFoundError(package)

    monkeypatch.setattr(importlib.metadata, "version", missing)
    with caplog.at_level("WARNING", logger="bounty_board.adapters.app_version"):
        lines = header_lines(tmp_path, None)
    assert lines[0] == "==== Bounty Board unknown started ====" and lines[2] == "flet unknown"
    assert "no version found for bounty-board" in caplog.text and "no installed metadata for flet" in caplog.text


def test_env_level_is_marked_from_log_level(tmp_path):
    assert header_lines(tmp_path, "DEBUG")[6].endswith("(from LOG_LEVEL)")


@pytest.mark.regression
def test_packaged_run_is_named(tmp_path, monkeypatch):
    """The Flet build sets no ``sys.frozen``: its executable beside the bundled Python says so."""
    (tmp_path / "bounty-board.exe").write_bytes(b"")
    monkeypatch.setattr(run_header.sys, "base_prefix", str(tmp_path))
    assert header_lines(tmp_path, None)[4] == "run from the packaged executable"


def test_a_source_run_is_named(tmp_path):
    assert header_lines(tmp_path, None)[4] == "run from source"


def test_log_run_header_writes_one_line_each(tmp_path, caplog):
    with caplog.at_level("INFO", logger="bounty_board.main"):
        log_run_header(logging.getLogger("bounty_board.main"), tmp_path, None)
    assert [r.message for r in caplog.records] == header_lines(tmp_path, None)


def test_the_version_the_app_reports_is_pyprojects():
    """The header (and the geocoder's User-Agent) read the installed metadata, stale until ``uv sync`` after a bump."""
    pyproject = tomllib.loads((Path(__file__).parents[2] / "pyproject.toml").read_text(encoding="utf-8"))
    assert importlib.metadata.version("bounty-board") == pyproject["project"]["version"]


def test_the_readme_version_badge_is_the_released_apps():
    """The README's version badge is written by hand: a bump that misses it shows the old version on the forges.

    From 1.0 on the README is the Rust app's, so its badge is the workspace version; a prerelease of the Rust app
    (``1.0.0-…``) still shows the Python app's, ``pyproject.toml``'s.
    """
    root = Path(__file__).parents[2]
    version = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    if "-" in version:
        version = tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))["project"]["version"]
    readme = (root / "README.md").read_text(encoding="utf-8")
    assert f"![Version {version}](https://img.shields.io/badge/version-{version}-" in readme
