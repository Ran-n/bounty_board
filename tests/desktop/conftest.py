#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:03:55.562348
Revised: 2026/10/08 13:03:55.562348

Desktop tests open the real app window (``tests.desktop.harness``) on a
throwaway data folder and drive it with the mouse and keyboard. They take
over the cursor, so they only run when asked for: ``pytest -m desktop``.
"""

import logging
import os
import subprocess
import sys
from pathlib import Path

import pytest

from bounty_board.bootstrap import paths

logger = logging.getLogger("bounty_board.tests.desktop")

if sys.platform != "win32":
    pytest.skip("desktop tests drive a Windows window", allow_module_level=True)

from tests.desktop.harness import TITLE  # noqa: E402
from tests.desktop.window import Window  # noqa: E402

ROOT = Path(__file__).parents[2]


@pytest.fixture(scope="module")
def home(tmp_path_factory) -> Path:
    return tmp_path_factory.mktemp("desktop_home")


@pytest.fixture(scope="module")
def window(home):
    env = {**os.environ, paths.HOME_ENV: str(home)}
    process = subprocess.Popen([sys.executable, "-m", "tests.desktop.harness"], cwd=ROOT, env=env)
    try:
        win = Window.wait_for(TITLE)
        win.to_front()
        win.shot(settle=2.0)  # first frame, flag pictures loaded
        yield win
    finally:
        _stop(process)


@pytest.fixture
def idle(window):
    """The window in front with no menu open and the cursor parked on empty space."""
    window.to_front()
    window.escape()
    window.move(*EMPTY_SPOT)
    window.shot(settle=0.5)
    return window


EMPTY_SPOT = (900, 700)


def _stop(process: subprocess.Popen) -> None:
    """Quit the harness the way a user would; kill it (and its window) if it doesn't go."""
    try:
        Window.wait_for(TITLE, timeout=1).close()
        process.wait(timeout=10)
    except (TimeoutError, subprocess.TimeoutExpired) as ex:
        logger.warning("harness did not quit (%s); killing it", ex)
        subprocess.run(["taskkill", "/PID", str(process.pid), "/T", "/F"], check=False, capture_output=True)
        process.wait(timeout=10)
