#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.806332
Revised: 2026/10/04 16:56:02.067894

Logging setup for the ``bounty_board`` logger tree.

Console + rotating file (everything) + rotating file (WARNING and up), all in
the shared format. ``LOG_LEVEL`` in the environment overrides the level.
"""

import logging
import logging.handlers
import os
from pathlib import Path

ROOT_LOGGER = "bounty_board"
LOG_FORMAT = "%(asctime)s [%(levelname)-8s] %(name)s: %(message)s"
DATE_FORMAT = "%Y-%m-%d %H:%M:%S"
_MAX_BYTES = 5_000_000
_BACKUPS = 3


def setup_logging(log_dir: Path, level: str | None = None) -> logging.Logger:
    """Configure the app logger tree once; calling it again replaces the handlers."""
    logger = logging.getLogger(ROOT_LOGGER)
    logger.setLevel((level or os.environ.get("LOG_LEVEL") or "INFO").upper())
    logger.propagate = False
    for handler in list(logger.handlers):
        logger.removeHandler(handler)
        handler.close()

    formatter = logging.Formatter(LOG_FORMAT, datefmt=DATE_FORMAT)
    console = logging.StreamHandler()
    main_file = _rotating(log_dir / "bounty_board.log")
    errors_file = _rotating(log_dir / "bounty_board-errors.log")
    errors_file.setLevel(logging.WARNING)
    for handler in (console, main_file, errors_file):
        handler.setFormatter(formatter)
        logger.addHandler(handler)

    # httpx logs one INFO line per request; only its warnings are interesting here.
    logging.getLogger("httpx").setLevel(logging.WARNING)
    return logger


def _rotating(path: Path) -> logging.Handler:
    path.parent.mkdir(parents=True, exist_ok=True)
    return logging.handlers.RotatingFileHandler(path, maxBytes=_MAX_BYTES, backupCount=_BACKUPS, encoding="utf-8")
