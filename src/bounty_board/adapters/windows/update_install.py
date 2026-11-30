#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:51.718345
Revised: 2026/11/15 00:36:50.630611

Swapping the packaged app's folder for a new version's, which Windows can't do while the app runs: its
executable and DLLs are locked. So the running app starts a helper and quits; the helper waits for it to be
gone, moves the app folder aside to ``<folder>.previous``, copies the new version in, and starts it.

The helper is the new version's own Python (``updates/<version>/app/pythonw.exe -m bounty_board
--finish-update ...``), told to run from that folder (``helper_env``): started with the running app's
environment, it would load its standard library and the app's code from the very folder it moves aside. It
runs with that folder as its working directory, so it holds nothing open in the app folder either.

The new version is started through its ``bounty-board.exe``, which takes no arguments, so the version it
replaced goes in ``UPDATED_ENV`` (read back by ``packaged.updated_from``).

An app put there by the installer keeps its uninstaller, which lives beside the app folder, and has its
new version recorded for Windows' list of installed apps (``installed.record_version``).

Every failure puts the old folder back if it was moved, writes ``updates/result.json`` (read by
``UpdateInstall.last_result`` at the next start) and starts the old version: the user is never left
without a working app.
"""

import ctypes
import json
import logging
import os
import shutil
import subprocess
import time
from collections.abc import Callable
from ctypes import wintypes
from pathlib import Path
from typing import Any

from bounty_board.adapters.windows.installed import record_version
from bounty_board.adapters.windows.packaged import EXECUTABLE, PYTHON_LAUNCHER, UPDATED_ENV, host_executable
from bounty_board.application.ports.updates import UpdateError, UpdateProblem

logger = logging.getLogger("bounty_board.update")

FINISH_FLAG = "--finish-update"
DETACHED = getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000) | getattr(subprocess, "DETACHED_PROCESS", 0x00000008)
WAIT_S = 60.0
"""How long the helper waits for the app to quit."""
MOVE_TRIES, MOVE_PAUSE_S = 60, 0.5
"""Windows lets go of a quit process's files a moment after it is gone, and a page or sign-in window left by an
app that crashed ends by itself within about 15 s: moving the folder aside is tried again for up to 30 seconds
before giving up."""
PREVIOUS = ".previous"
PROBE = ".update-test"
APP_CODE = Path("data", "flutter_assets", "app", "app.zip")
"""The app's own code inside a built folder; Python imports it straight from the zip."""
OWN_PYTHON = ("PYTHONHOME", "PYTHONPATH", "PYTHONINSPECT")
"""Set by a built executable for its own Python; never passed on to another version's."""

type Popen = Callable[..., Any]


def previous_folder(target: Path) -> Path:
    return target.with_name(target.name + PREVIOUS)


def can_write(folder: Path) -> bool:
    """Whether a file can be created (and removed) in ``folder``."""
    probe = folder / PROBE
    try:
        probe.write_bytes(b"")
        probe.unlink()
    except OSError as ex:
        logger.warning("the app folder %s can't be written: %s", folder, ex)
        return False
    return True


def clean_env(**extra: str) -> dict[str, str]:
    """This process's environment without what belongs to its own Python or Flet, plus ``extra``."""
    env = {k: v for k, v in os.environ.items() if k.upper() not in OWN_PYTHON and not k.upper().startswith("FLET_")}
    env.pop(UPDATED_ENV, None)
    return {**env, **extra}


def helper_env(prepared: Path) -> dict[str, str]:
    """The environment for the new version's Python: its own standard library, packages and code."""
    return clean_env(
        PYTHONHOME=str(prepared),
        PYTHONPATH=os.pathsep.join([str(prepared / APP_CODE), str(prepared / "site-packages")]),
        PYTHONNOUSERSITE="1",
        PYTHONDONTWRITEBYTECODE="1",
    )


def helper_argv(prepared: Path, target: Path, pid: int, old_version: str) -> list[str]:
    return [
        str(prepared / PYTHON_LAUNCHER),
        "-m",
        "bounty_board",
        FINISH_FLAG,
        "--source",
        str(prepared),
        "--target",
        str(target),
        "--wait-pid",
        str(pid),
        "--from-version",
        old_version,
    ]


def start_helper(prepared: Path, target: Path, pid: int, old_version: str, popen: Popen = subprocess.Popen) -> None:
    """Start the helper, detached and windowless; ``UpdateError`` (``START``) when Windows refuses."""
    argv = helper_argv(prepared, target, pid, old_version)
    try:
        popen(argv, cwd=str(prepared), env=helper_env(prepared), close_fds=True, creationflags=DETACHED)
    except OSError as ex:
        raise UpdateError(UpdateProblem.START, f"starting {argv[0]}: {ex}") from ex
    logger.info("update helper started from %s (waiting for pid %d)", prepared, pid)


_SYNCHRONIZE, _WAIT_OBJECT_0, _INVALID_PARAMETER = 0x00100000, 0, 87


def wait_for_exit(pid: int, timeout_s: float, load: Callable[..., Any] = ctypes.WinDLL) -> bool:
    """Whether process ``pid`` is gone, waiting up to ``timeout_s`` seconds for it. ``load`` opens kernel32."""
    kernel32 = load("kernel32", use_last_error=True)
    kernel32.OpenProcess.restype = wintypes.HANDLE
    kernel32.OpenProcess.argtypes = (wintypes.DWORD, wintypes.BOOL, wintypes.DWORD)
    kernel32.WaitForSingleObject.argtypes = (wintypes.HANDLE, wintypes.DWORD)
    kernel32.CloseHandle.argtypes = (wintypes.HANDLE,)
    handle = kernel32.OpenProcess(_SYNCHRONIZE, False, pid)
    if not handle:
        error = ctypes.get_last_error()
        if error == _INVALID_PARAMETER:  # no such process: already gone
            return True
        logger.error("could not watch process %d (error %d)", pid, error)
        return False
    try:
        return kernel32.WaitForSingleObject(handle, int(timeout_s * 1000)) == _WAIT_OBJECT_0
    finally:
        kernel32.CloseHandle(handle)


def finish(
    target: Path,
    new: Path,
    old_version: str,
    pid: int,
    result_file: Path,
    *,
    wait: Callable[[int, float], bool] = wait_for_exit,
    popen: Popen = subprocess.Popen,
    pause: Callable[[float], None] = time.sleep,
    record: Callable[[Path, str], object] = record_version,
) -> int:
    """The helper's work: replace ``target`` with a copy of ``new`` once ``pid`` is gone, then start it. On any
    failure the old folder is put back, ``result_file`` says why, and the old version starts. Its exit code.
    ``record`` tells Windows the installed version changed, when the app came from the installer."""
    version = new.parent.name
    logger.info("updating %s from %s to %s", target, old_version, version)
    previous = previous_folder(target)
    moved = False
    try:
        if not wait(pid, WAIT_S):
            raise UpdateError(UpdateProblem.BUSY, f"process {pid} still running after {WAIT_S:.0f} s")
        if previous.exists():
            logger.info("removing %s left from an earlier update", previous)
            shutil.rmtree(previous)
        _move_aside(target, previous, pause)
        moved = True
        try:
            shutil.copytree(new, target)
        except OSError as ex:
            raise UpdateError(UpdateProblem.COPY, f"copying {new} to {target}: {ex}") from ex
        record(target, version)
        _launch(target / EXECUTABLE, clean_env(**{UPDATED_ENV: old_version}), popen)
    except (UpdateError, OSError) as ex:
        problem = ex.problem if isinstance(ex, UpdateError) else UpdateProblem.BUSY
        logger.error("the update to %s failed: %s", version, ex)
        runnable = _restore(target, previous) if moved else target
        _write_result(result_file, version, problem, str(ex))
        try:
            _launch(runnable / EXECUTABLE, clean_env(), popen)
        except OSError as again:
            logger.critical("could not start the old version from %s either: %s", runnable, again)
        return 1
    logger.info("updated to %s; started %s", version, target / EXECUTABLE)
    return 0


def _move_aside(target: Path, previous: Path, pause: Callable[[float], None]) -> None:
    for attempt in range(1, MOVE_TRIES):
        try:
            os.replace(target, previous)
            return
        except PermissionError as ex:
            logger.info("%s is still in use (try %d of %d): %s", target, attempt, MOVE_TRIES, ex)
            pause(MOVE_PAUSE_S)
    try:
        os.replace(target, previous)
    except PermissionError as ex:
        raise UpdateError(UpdateProblem.BUSY, f"moving {target} aside: {ex}") from ex


def _restore(target: Path, previous: Path) -> Path:
    """Put the old folder back where it was; where the old version can be started from now."""
    try:
        if target.exists():
            shutil.rmtree(target)
        os.replace(previous, target)
    except OSError as ex:
        logger.critical("could not put the old version back from %s: %s", previous, ex)
        return previous
    logger.info("the old version is back in %s", target)
    return target


def _write_result(result_file: Path, version: str, problem: UpdateProblem, detail: str) -> None:
    try:
        result_file.parent.mkdir(parents=True, exist_ok=True)
        payload = {"ok": False, "version": version, "problem": str(problem), "detail": detail}
        result_file.write_text(json.dumps(payload), encoding="utf-8")
    except OSError as ex:
        logger.error("could not record the failed update in %s: %s", result_file, ex)


def _launch(exe: Path, env: dict[str, str], popen: Popen) -> None:
    popen([str(exe)], cwd=str(exe.parent), env=env, close_fds=True, creationflags=DETACHED)


class WindowsUpdateInstaller:
    """``UpdateInstaller`` for the built app (``flet build windows``)."""

    def __init__(self, popen: Popen = subprocess.Popen, pid: Callable[[], int] = os.getpid) -> None:
        self._popen = popen
        self._pid = pid

    def app_folder(self) -> Path | None:
        host = host_executable()
        return host.parent if host is not None else None

    def can_write(self, folder: Path) -> bool:
        return can_write(folder)

    def leftover(self) -> Path | None:
        app = self.app_folder()
        if app is None:
            return None
        previous = previous_folder(app)
        return previous if previous.exists() else None

    def start(self, prepared: Path, target: Path, old_version: str) -> None:
        start_helper(prepared, target, self._pid(), old_version, self._popen)
