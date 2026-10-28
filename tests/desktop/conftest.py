#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:03:55.562348
Revised: 2026/10/28 16:55:43.013052

Desktop tests open the real app window (``tests.desktop.harness``) on a
throwaway data folder and drive it like a person would, but through
posted window messages (``tests.desktop.window``), leaving the user's
mouse and keyboard alone; they still open a window, so they only run when
asked for: ``pytest -m desktop``. The few that need real input are marked
``desktop_real`` (``pytest -m desktop_real``).

Each test module gets a window of its own on a fresh data folder, so what
one module changes never shows up in another.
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

from tests.desktop import remote  # noqa: E402
from tests.desktop.app_data import AppData, wait_until  # noqa: E402
from tests.desktop.board import rest  # noqa: E402
from tests.desktop.harness import PID_FILE, TITLE  # noqa: E402
from tests.desktop.tray import Tray  # noqa: E402
from tests.desktop.window import Window  # noqa: E402

ROOT = Path(__file__).parents[2]


class Harness:
    """The harness process and its window, on one data folder that outlives restarts."""

    def __init__(self, home: Path, env: dict[str, str] | None = None) -> None:
        self.home = home
        self.env = env or {}
        """Extra environment for the harness process (e.g. ``world.QUESTIONNAIRE_ENV``)."""
        self.data = AppData(home)
        self.process: subprocess.Popen | None = None
        self.window: Window | None = None

    def launch(self) -> Window:
        if Window.find(TITLE) is not None:
            raise RuntimeError(f"a window titled {TITLE!r} is already open: close it first")
        env = {**os.environ, paths.HOME_ENV: str(self.home), **self.env}
        self.process = subprocess.Popen([sys.executable, "-m", "tests.desktop.harness"], cwd=ROOT, env=env)
        try:
            self.window = Window.wait_for(TITLE)
            self.window.shot(settle=2.0)  # first frame, flag pictures loaded
        except BaseException:
            # the fixture's own clean-up never runs when launching fails: a window showing up late would stay
            # open and turn every later test into "already open"
            self.stop()
            raise
        return self.window

    @property
    def tray(self) -> Tray:
        pid = int((self.home / PID_FILE).read_text(encoding="utf-8"))
        return Tray(pid)

    def scroll(self, where: str) -> None:
        """Scroll the open tab to its ``top`` or ``end`` (``tests.desktop.remote`` says why it isn't a wheel turn)."""
        (self.home / remote.ERROR_FILE).unlink(missing_ok=True)
        command = self.home / remote.COMMAND_FILE
        command.write_text(where, encoding="utf-8")
        wait_until(lambda: not command.exists(), f"the harness to scroll to the {where}")
        error = self.home / remote.ERROR_FILE
        if error.exists():
            raise AssertionError(f"could not scroll to the {where}: {error.read_text(encoding='utf-8')}")
        self.window.shot(settle=0.6)

    def wait_for_exit(self, timeout: float = 15) -> int:
        """The process's exit code once it has quit by itself."""
        return self.process.wait(timeout=timeout)

    def restart(self) -> Window:
        """Quit with the window's close button (as a user would) and start again on the same data folder."""
        self.window.close()
        code = self.wait_for_exit()
        assert code == 0, f"the harness exited with {code}"
        return self.launch()

    def stop(self) -> None:
        """Quit the way a user would; kill the process (and its window) if it doesn't go."""
        if self.process is None or self.process.poll() is not None:
            return
        try:
            window = Window.find(TITLE)
            if window is not None:
                window.close()
            self.process.wait(timeout=10)
        except subprocess.TimeoutExpired as ex:
            logger.warning("harness did not quit (%s); killing it", ex)
            subprocess.run(["taskkill", "/PID", str(self.process.pid), "/T", "/F"], check=False, capture_output=True)
            self.process.wait(timeout=10)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_makereport(item, call):
    """Save a screenshot of the window next to the data folder when a desktop test fails."""
    report = yield
    harness = getattr(item, "funcargs", {}).get("app")
    if report.failed and call.when == "call" and isinstance(harness, Harness) and harness.window.visible:
        path = harness.home.parent / f"{item.name}.png"
        harness.window.shot(settle=0).save(path)
        report.sections.append(("screenshot", str(path)))
    return report


@pytest.fixture(scope="module")
def home(tmp_path_factory) -> Path:
    return tmp_path_factory.mktemp("desktop_home")


@pytest.fixture(scope="module")
def app(home):
    harness = Harness(home)
    harness.launch()
    try:
        yield harness
    finally:
        harness.stop()


@pytest.fixture(scope="module")
def window(app) -> Window:
    return app.window


@pytest.fixture(scope="module")
def data(app) -> AppData:
    return app.data


@pytest.fixture
def idle(app):
    """The window with no menu open and the pointer resting on empty space."""
    window = app.window
    window.escape()
    rest(window)
    window.shot(settle=0.5)
    return window
