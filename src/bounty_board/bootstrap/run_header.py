#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:13.151272
Revised: 2026/11/11 17:09:35.024762

The block each run's log starts with: which build, Python, Flet and Windows
wrote it, where its data lives, and at what level. It is what makes a log
readable by someone who didn't produce it; the diagnostics bundle reuses it,
so the data folder is written from ``~`` when it is under the user's home: the
home folder's name is the Windows user name.
"""

import importlib.metadata
import logging
import os
import platform
import sys
from pathlib import Path

from bounty_board.adapters.windows.packaged import PACKAGE, app_version, host_executable

logger = logging.getLogger("bounty_board.run")


def header_lines(data_dir: Path, env_level: str | None) -> list[str]:
    """The header, one line each; ``env_level`` is what ``LOG_LEVEL`` set, if anything."""
    level = logging.getLevelName(logging.getLogger("bounty_board").getEffectiveLevel())
    packaged = host_executable() is not None
    return [
        f"==== Bounty Board {_app_version()} started ====",
        f"python {platform.python_version()} ({platform.python_implementation()}, "
        f"{'64-bit' if sys.maxsize > 2**32 else '32-bit'})",
        f"flet {_version('flet')}",
        f"windows {platform.version()}",
        "run from the packaged executable" if packaged else "run from source",
        f"data folder {shown_path(data_dir)}",
        f"log level {level}" + (" (from LOG_LEVEL)" if env_level else ""),
        f"pid {os.getpid()}",
    ]


def shown_path(path: Path) -> Path:
    """``path`` with the user's home folder written as ``~``, so a shared log doesn't carry the user name."""
    try:
        return Path("~") / path.relative_to(Path.home())
    except ValueError:
        return path


def log_run_header(log: logging.Logger, data_dir: Path, env_level: str | None) -> None:
    for line in header_lines(data_dir, env_level):
        log.info("%s", line)


def _app_version() -> str:
    version = app_version()
    if version is None:
        logger.warning("no version found for %s: it shows as unknown", PACKAGE)
        return "unknown"
    return version


def _version(package: str) -> str:
    try:
        return importlib.metadata.version(package)
    except importlib.metadata.PackageNotFoundError:
        logger.warning("no installed metadata for %s: its version shows as unknown", package)
        return "unknown"
