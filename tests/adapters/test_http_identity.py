#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/01 16:26:29.218598
Revised: 2026/11/01 17:05:26.736402

``http_identity``: the User-Agents, the geocoder's carrying the installed version.
"""

import importlib.metadata

from bounty_board.adapters import http_identity


def test_the_version_is_the_installed_one():
    assert http_identity._version() == importlib.metadata.version("bounty-board")
    assert http_identity._version() in http_identity.GEOCODER_USER_AGENT


def test_without_installed_metadata_the_version_is_unknown_and_logged(monkeypatch, caplog):
    def missing(_name):
        raise importlib.metadata.PackageNotFoundError(_name)

    monkeypatch.setattr(importlib.metadata, "version", missing)
    with caplog.at_level("WARNING", logger="bounty_board.adapters.http_identity"):
        assert http_identity._version() == "unknown"
    assert "no installed metadata for bounty-board" in caplog.text
