#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 17:00:05.320730
Revised: 2026/10/19 17:03:35.031265

Where the app keeps its data: ``BOUNTY_BOARD_HOME`` first, else
``%LOCALAPPDATA%\\bounty_board``, else ``~/.local/share/bounty_board``;
every folder is made on first use.
"""

from pathlib import Path

import pytest

from bounty_board.bootstrap import paths


@pytest.fixture
def no_env(monkeypatch):
    monkeypatch.delenv(paths.HOME_ENV, raising=False)
    monkeypatch.delenv("LOCALAPPDATA", raising=False)
    return monkeypatch


def test_the_override_wins(no_env, tmp_path):
    no_env.setenv(paths.HOME_ENV, str(tmp_path / "over"))
    no_env.setenv("LOCALAPPDATA", str(tmp_path / "local"))
    assert paths.data_dir() == tmp_path / "over" and (tmp_path / "over").is_dir()
    assert not (tmp_path / "local").exists()


def test_local_app_data_on_windows(no_env, tmp_path):
    no_env.setenv("LOCALAPPDATA", str(tmp_path))
    assert paths.data_dir() == tmp_path / "bounty_board" and (tmp_path / "bounty_board").is_dir()


def test_falls_back_to_the_home_folder(no_env, tmp_path):
    no_env.setattr(Path, "home", classmethod(lambda cls: tmp_path))
    assert paths.data_dir() == tmp_path / ".local" / "share" / "bounty_board"


def test_an_empty_override_is_ignored(no_env, tmp_path):
    no_env.setenv(paths.HOME_ENV, "")
    no_env.setenv("LOCALAPPDATA", str(tmp_path))
    assert paths.data_dir() == tmp_path / "bounty_board"


def test_files_and_folders_inside_it(no_env, tmp_path):
    no_env.setenv(paths.HOME_ENV, str(tmp_path))
    assert paths.db_path() == tmp_path / "bounty_board.db"
    assert paths.settings_path() == tmp_path / "settings.json"
    assert paths.instance_lock_path() == tmp_path / "instance.lock"
    assert paths.log_dir() == tmp_path / "logs" and (tmp_path / "logs").is_dir()
