#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:52.152450
Revised: 2026/11/15 00:18:07.297716

``app_version``: the one place the running app's version (and Flet's, for the run header) is read, ``unknown``
and a warning when it can't be told.
"""

import importlib.metadata
import logging
import tomllib
from pathlib import Path

from bounty_board.adapters import app_version as av
from bounty_board.adapters.windows import packaged

LOGGER = "bounty_board.adapters.app_version"
PYPROJECT = Path(__file__).parents[2] / "pyproject.toml"


def test_the_version_is_the_one_in_pyproject():
    assert av.app_version() == tomllib.loads(PYPROJECT.read_text(encoding="utf-8"))["project"]["version"]


def test_a_built_app_without_metadata_reads_its_executable(monkeypatch):
    monkeypatch.setattr(packaged, "app_version", lambda: "0.16.1")
    assert av.app_version() == "0.16.1"


def test_no_version_at_all_is_unknown_and_logged(monkeypatch, caplog):
    monkeypatch.setattr(packaged, "app_version", lambda: None)
    with caplog.at_level(logging.WARNING, LOGGER):
        assert av.app_version() == av.UNKNOWN == "unknown"
    assert [r.levelno for r in caplog.records if r.name == LOGGER] == [logging.WARNING]
    assert "no version found for bounty-board" in caplog.text


def test_an_installed_package_gives_its_version():
    assert av.package_version("flet") == importlib.metadata.version("flet")


def test_a_package_without_metadata_is_unknown_and_logged(caplog):
    with caplog.at_level(logging.WARNING, LOGGER):
        assert av.package_version("no-such-package-here") == "unknown"
    assert "no installed metadata for no-such-package-here" in caplog.text
