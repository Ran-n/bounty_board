#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.878451
Revised: 2026/11/13 14:04:25.111635

Filesystem locations for everything the app writes at runtime.

All runtime data lives in one per-user folder (``%LOCALAPPDATA%\\bounty_board``
on Windows). ``BOUNTY_BOARD_HOME`` overrides it, which the test suite uses to
keep every run isolated from the real data.
"""

import os
from pathlib import Path

APP_NAME = "bounty_board"
HOME_ENV = "BOUNTY_BOARD_HOME"
UPDATES = "updates"
"""The data folder's folder for updates."""


def data_dir() -> Path:
    override = os.environ.get(HOME_ENV)
    if override:
        base = Path(override)
    else:
        local = os.environ.get("LOCALAPPDATA")
        base = (Path(local) if local else Path.home() / ".local" / "share") / APP_NAME
    base.mkdir(parents=True, exist_ok=True)
    return base


def db_path() -> Path:
    return data_dir() / "bounty_board.db"


def settings_path() -> Path:
    return data_dir() / "settings.json"


def log_dir() -> Path:
    path = data_dir() / "logs"
    path.mkdir(parents=True, exist_ok=True)
    return path


def updates_dir() -> Path:
    """Where updates are downloaded and unpacked (``<version>/app``), and the helper's ``result.json``."""
    return data_dir() / UPDATES


def instance_lock_path() -> Path:
    return data_dir() / "instance.lock"
