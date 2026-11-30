#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 19:11:44.896685
Revised: 2026/11/15 00:17:40.069467

What the app shares with its Windows installer (``installer/bounty-board.iss``, Inno Setup), which
``tests/test_installer.py`` holds to the names here.

The installer puts the app in ``<chosen folder>\\app`` and its uninstaller beside that folder, not inside it:
an update from inside the app swaps the whole app folder (``update_install``), and the uninstaller must
outlive the swap.

``RunningMark`` is a named mutex the running app holds. Setup and the uninstaller look for it and ask for the
app to be quit first: its files can't be replaced or deleted while it runs. Only the app itself holds it; its
second windows and the update helper end by themselves.

``record_version`` keeps the version Windows lists under Installed apps true after an update from inside the
app, which the installer never sees. A copy unzipped from the release zip has no such entry and is left alone.
"""

import ctypes
import logging
from ctypes import wintypes
from pathlib import Path

logger = logging.getLogger("bounty_board.adapters.windows.installed")

APP_ID = "{63188584-314C-4F03-89E1-750595EFA7AE}"
"""The installer's ``AppId``: the same for every version, so a new one installs over the old."""
UNINSTALL_KEY = rf"Software\Microsoft\Windows\CurrentVersion\Uninstall\{APP_ID}_is1"
"""Where Inno Setup registers a per-user install (under ``HKEY_CURRENT_USER``)."""
APP_SUBFOLDER = "app"
RUNNING_MUTEX = "BountyBoard.Running"


def record_version(app_folder: Path, version: str, registry=None, key: str = UNINSTALL_KEY) -> bool:
    """Write ``version`` as the installed one when ``app_folder`` is the installer's; whether it was written.
    A failure is logged, never raised: the update itself is done."""
    if registry is None:
        import winreg as registry  # Windows-only module, imported only when used
    access = registry.KEY_QUERY_VALUE | registry.KEY_SET_VALUE
    try:
        with registry.OpenKey(registry.HKEY_CURRENT_USER, key, 0, access) as entry:
            location, _ = registry.QueryValueEx(entry, "InstallLocation")
            if not _same_folder(Path(str(location)) / APP_SUBFOLDER, app_folder):
                logger.debug("%s is not the installed copy (%s): its version is left alone", app_folder, location)
                return False
            registry.SetValueEx(entry, "DisplayVersion", 0, registry.REG_SZ, version)
    except FileNotFoundError:
        logger.debug("not installed by the installer: no version to record")
        return False
    except OSError as ex:
        logger.warning("could not record version %s as the installed one: %s", version, ex)
        return False
    logger.info("recorded %s as the installed version", version)
    return True


def _same_folder(a: Path, b: Path) -> bool:
    return str(a).rstrip("\\/").casefold() == str(b).rstrip("\\/").casefold()


class RunningMark:
    """The named mutex that tells the installer the app is running, from ``hold()`` to ``release()``."""

    def __init__(self, name: str = RUNNING_MUTEX) -> None:
        self._name = name
        self._handle: int | None = None
        self._kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        self._kernel32.CreateMutexW.restype = wintypes.HANDLE
        self._kernel32.CreateMutexW.argtypes = (ctypes.c_void_p, wintypes.BOOL, wintypes.LPCWSTR)
        self._kernel32.CloseHandle.argtypes = (wintypes.HANDLE,)

    def hold(self) -> bool:
        """Whether the mutex is held now. Without it the app still runs; only the installer can't tell."""
        if self._handle is None:
            handle = self._kernel32.CreateMutexW(None, False, self._name)
            if not handle:
                logger.warning(
                    "could not create the mutex %s (error %d): the installer won't know the app is running",
                    self._name,
                    ctypes.get_last_error(),
                )
                return False
            self._handle = handle
        return True

    def release(self) -> None:
        if self._handle is not None:
            self._kernel32.CloseHandle(self._handle)
            self._handle = None
