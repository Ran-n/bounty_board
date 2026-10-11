#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.806332
Revised: 2026/10/10 15:35:14.628131

Logging setup: console + rotating file (everything) + rotating file (WARNING
and up), all in the shared format with milliseconds and the thread name.

The handlers sit on the root logger, so third-party libraries (Flet, asyncio,
Python warnings) reach the files too, at WARNING and up; the ``bounty_board``
tree logs at its own level: INFO, DEBUG while the "Detailed log" setting is
on, or whatever ``LOG_LEVEL`` in the environment says (that always wins).
"""

import logging
import logging.handlers
import os
from pathlib import Path

ROOT_LOGGER = "bounty_board"
LOG_FORMAT = "%(asctime)s.%(msecs)03d [%(levelname)-8s] %(threadName)s %(name)s: %(message)s"
DATE_FORMAT = "%Y-%m-%d %H:%M:%S"
LEVEL_ENV = "LOG_LEVEL"
MAIN_LOG = "bounty_board.log"
ERRORS_LOG = "bounty_board-errors.log"
_OWN_HANDLER = "bounty_board"
"""Name given to every handler set up here, so a second setup replaces only these (pytest's ``caplog`` stays)."""
_MAX_BYTES = 5_000_000
_BACKUPS = 3
_QUIET = {
    # httpx logs one INFO line per request; only its warnings are interesting here.
    "httpx": logging.WARNING,
    # Flet sets these two to INFO when imported, which would put its internals into the files.
    "flet_components": logging.WARNING,
    "flet_object_patch": logging.WARNING,
}

logger = logging.getLogger("bounty_board.logging")


def level_from_env() -> str | None:
    """The level ``LOG_LEVEL`` asks for, upper-cased; ``None`` when it isn't set."""
    value = os.environ.get(LEVEL_ENV, "").strip()
    return value.upper() or None


def setup_logging(log_dir: Path, level: str | None = None) -> logging.Logger:
    """Configure logging; calling it again replaces only the handlers it added before."""
    root = logging.getLogger()
    for handler in [h for h in root.handlers if h.name == _OWN_HANDLER]:
        root.removeHandler(handler)
        handler.close()
    root.setLevel(logging.WARNING)

    formatter = logging.Formatter(LOG_FORMAT, datefmt=DATE_FORMAT)
    console = logging.StreamHandler()
    main_file = _rotating(log_dir / MAIN_LOG)
    errors_file = _rotating(log_dir / ERRORS_LOG)
    errors_file.setLevel(logging.WARNING)
    for handler in (console, main_file, errors_file):
        handler.name = _OWN_HANDLER
        handler.setFormatter(formatter)
        root.addHandler(handler)

    app = logging.getLogger(ROOT_LOGGER)
    app.setLevel((level or level_from_env() or "INFO").upper())
    app.propagate = True
    for name, quiet in _QUIET.items():
        logging.getLogger(name).setLevel(quiet)
    logging.captureWarnings(True)  # shown warnings go to the files, not to a stderr nobody sees
    return app


def apply_level(debug: bool) -> None:
    """Switch the app's loggers between DEBUG and INFO, unless ``LOG_LEVEL`` set the level; marks each change."""
    if level_from_env() is not None:
        return
    app = logging.getLogger(ROOT_LOGGER)
    wanted = logging.DEBUG if debug else logging.INFO
    if app.level == wanted:
        return
    if not debug:
        logger.info("detailed log off")
    app.setLevel(wanted)
    if debug:
        logger.info("detailed log on")


def _rotating(path: Path) -> logging.Handler:
    path.parent.mkdir(parents=True, exist_ok=True)
    return logging.handlers.RotatingFileHandler(path, maxBytes=_MAX_BYTES, backupCount=_BACKUPS, encoding="utf-8")
