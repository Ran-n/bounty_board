#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/11 16:55:35.978346
Revised: 2026/11/15 00:17:40.392890

The app built by ``flet build windows``: a Flutter ``bounty-board.exe`` that runs
the bundled Python (3.12) in its own process, with no package metadata and no
``sys.frozen``. That Python's home (``sys.base_prefix``) is the build folder, so
the executable beside it says the app is packaged, and its version resource,
which ``flet build`` writes from ``pyproject.toml``, says which version.

The executable reads any command-line argument as the address of a Flet server,
so a second copy of the app can't be started through it: ``python_launcher``
is the ``pythonw.exe`` shipped beside it (``scripts/build_windows.py``), which
runs the same code with the environment the executable gave its Python.
"""

import ctypes
import importlib.metadata
import logging
import os
import sys
from ctypes import wintypes
from pathlib import Path

logger = logging.getLogger("bounty_board.adapters.windows.packaged")

PACKAGE = "bounty-board"
EXECUTABLE = "bounty-board.exe"
"""``[tool.flet] artifact`` plus ``.exe``."""
PYTHON_LAUNCHER = "pythonw.exe"
MINIMIZED_ENV = "BOUNTY_BOARD_MINIMIZED"
"""Set to ``1`` by the start-at-logon launcher, since the executable takes no ``--minimized``."""
UPDATED_ENV = "BOUNTY_BOARD_UPDATED_FROM"
"""The version an update just replaced, set by the update helper for the new version's first start (the
executable takes no ``--updated``)."""


def host_executable(home: Path | None = None) -> Path | None:
    """The built ``bounty-board.exe`` this Python belongs to, or ``None`` when run from source."""
    exe = (home or Path(sys.base_prefix)) / EXECUTABLE
    return exe if exe.is_file() else None


def python_launcher(host: Path) -> Path:
    """The windowless interpreter shipped beside ``host``."""
    return host.with_name(PYTHON_LAUNCHER)


def started_minimized() -> bool:
    """Whether the start-at-logon launcher asked for the tray; taken out so a second window doesn't inherit it."""
    return os.environ.pop(MINIMIZED_ENV, "") == "1"


def updated_from() -> str | None:
    """The version this start replaced, when an update just started it; taken out so a second window (or the next
    start) doesn't inherit it."""
    return os.environ.pop(UPDATED_ENV, "") or None


def app_version(home: Path | None = None) -> str | None:
    """The installed package's version, else the built executable's, else ``None``."""
    try:
        return importlib.metadata.version(PACKAGE)
    except importlib.metadata.PackageNotFoundError:
        host = host_executable(home)
        return file_version(host) if host is not None else None


def file_version(path: Path) -> str | None:
    """``major.minor.patch`` from the Windows version resource of ``path``, or ``None`` when it has none."""
    version = ctypes.WinDLL("version", use_last_error=True)
    version.GetFileVersionInfoSizeW.argtypes = [wintypes.LPCWSTR, ctypes.POINTER(wintypes.DWORD)]
    version.GetFileVersionInfoW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p]
    version.VerQueryValueW.argtypes = [
        ctypes.c_void_p,
        wintypes.LPCWSTR,
        ctypes.POINTER(ctypes.c_void_p),
        ctypes.POINTER(wintypes.UINT),
    ]
    size = version.GetFileVersionInfoSizeW(str(path), None)
    if not size:
        logger.warning("%s has no version resource (error %d)", path.name, ctypes.get_last_error())
        return None
    data = ctypes.create_string_buffer(size)
    if not version.GetFileVersionInfoW(str(path), 0, size, data):
        logger.warning("could not read the version of %s", path.name)
        return None
    info, length = ctypes.c_void_p(), wintypes.UINT()
    if not version.VerQueryValueW(data, "\\", ctypes.byref(info), ctypes.byref(length)) or not length.value:
        logger.warning("%s has no fixed version information", path.name)
        return None
    fixed = ctypes.cast(info, ctypes.POINTER(wintypes.DWORD * 13)).contents
    ms, ls = fixed[2], fixed[3]  # dwFileVersionMS, dwFileVersionLS, after dwSignature and dwStrucVersion
    return f"{ms >> 16}.{ms & 0xFFFF}.{ls >> 16}"
