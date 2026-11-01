#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:13.542260
Revised: 2026/11/01 17:05:22.158851

The run header each log starts with.
"""

import importlib.metadata
import logging
import platform
import tomllib
from pathlib import Path

from bounty_board.bootstrap import run_header
from bounty_board.bootstrap.run_header import header_lines, log_run_header


def test_header_names_version_python_flet_windows_and_data_folder(tmp_path):
    lines = header_lines(tmp_path, None)
    version = importlib.metadata.version("bounty-board")
    assert lines[0] == f"==== Bounty Board {version} started ===="
    assert lines[1].startswith(f"python {platform.python_version()} (")
    assert lines[2] == "flet " + importlib.metadata.version("flet")
    assert lines[3] == f"windows {platform.version()}"
    assert lines[4] == "run from source"
    assert lines[5] == f"data folder {tmp_path}"
    assert lines[6].startswith("log level ") and "LOG_LEVEL" not in lines[6]
    assert lines[7].startswith("pid ")


def test_missing_package_metadata_gives_unknown_and_a_warning(tmp_path, monkeypatch, caplog):
    def missing(package):
        raise importlib.metadata.PackageNotFoundError(package)

    monkeypatch.setattr(importlib.metadata, "version", missing)
    with caplog.at_level("WARNING", logger="bounty_board.run"):
        lines = header_lines(tmp_path, None)
    assert lines[0] == "==== Bounty Board unknown started ====" and lines[2] == "flet unknown"
    assert "version shows as unknown" in caplog.text


def test_env_level_is_marked_from_log_level(tmp_path):
    assert header_lines(tmp_path, "DEBUG")[6].endswith("(from LOG_LEVEL)")


def test_packaged_run_is_named(tmp_path, monkeypatch):
    monkeypatch.setattr(run_header.sys, "frozen", True, raising=False)
    assert header_lines(tmp_path, None)[4] == "run from the packaged executable"


def test_log_run_header_writes_one_line_each(tmp_path, caplog):
    with caplog.at_level("INFO", logger="bounty_board.main"):
        log_run_header(logging.getLogger("bounty_board.main"), tmp_path, None)
    assert [r.message for r in caplog.records] == header_lines(tmp_path, None)


def test_the_version_the_app_reports_is_pyprojects():
    """The header (and the geocoder's User-Agent) read the installed metadata, stale until ``uv sync`` after a bump."""
    pyproject = tomllib.loads((Path(__file__).parents[2] / "pyproject.toml").read_text(encoding="utf-8"))
    assert importlib.metadata.version("bounty-board") == pyproject["project"]["version"]
