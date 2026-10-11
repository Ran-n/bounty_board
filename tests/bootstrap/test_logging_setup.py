#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 15:35:13.377161
Revised: 2026/10/10 15:35:13.377161

Logging setup: what reaches the main and errors files, at which level, from
the app and from third parties, and that a second setup leaves foreign
handlers (pytest's ``caplog``) alone. Also the Detailed log switch.
"""

import logging
import warnings

import pytest

from bounty_board.bootstrap import logging_setup
from bounty_board.bootstrap.logging_setup import ERRORS_LOG, MAIN_LOG, apply_level, setup_logging


def _own() -> list[logging.Handler]:
    return [h for h in logging.getLogger().handlers if h.name == logging_setup._OWN_HANDLER]


@pytest.fixture
def logs(tmp_path, monkeypatch):
    """Logging set up into ``tmp_path``; afterwards the handlers are closed so Windows can delete the files."""
    monkeypatch.delenv("LOG_LEVEL", raising=False)
    app = logging.getLogger("bounty_board")
    before = app.level, logging.getLogger().level
    yield tmp_path
    for handler in _own():
        logging.getLogger().removeHandler(handler)
        handler.close()
    logging.captureWarnings(False)
    app.setLevel(before[0])
    logging.getLogger().setLevel(before[1])


def _read(folder, name) -> str:
    for handler in _own():
        handler.flush()
    return (folder / name).read_text(encoding="utf-8")


def test_app_lines_reach_the_main_file_with_thread_name(logs):
    setup_logging(logs)
    logging.getLogger("bounty_board.x").info("hello there")
    line = next(x for x in _read(logs, MAIN_LOG).splitlines() if "hello there" in x)
    assert "[INFO    ] MainThread bounty_board.x: hello there" in line
    assert line[19] == "." and line[20:23].isdigit()  # milliseconds
    assert "hello there" not in _read(logs, ERRORS_LOG)


def test_third_party_warnings_reach_the_files_and_info_does_not(logs):
    setup_logging(logs)
    logging.getLogger("flet").warning("flet trouble")
    logging.getLogger("flet").info("flet chatter")
    assert "flet trouble" in _read(logs, MAIN_LOG) and "flet trouble" in _read(logs, ERRORS_LOG)
    assert "flet chatter" not in _read(logs, MAIN_LOG)


def test_flets_own_info_loggers_are_quieted(logs):
    setup_logging(logs)
    logging.getLogger("flet_components").info("component chatter")
    assert "component chatter" not in _read(logs, MAIN_LOG)


def test_errors_file_holds_warning_and_up_only(logs):
    setup_logging(logs)
    log = logging.getLogger("bounty_board.x")
    log.info("just info")
    log.warning("a warning")
    log.error("an error")
    errors = _read(logs, ERRORS_LOG)
    assert "a warning" in errors and "an error" in errors and "just info" not in errors


def test_log_level_env_overrides(logs, monkeypatch):
    monkeypatch.setenv("LOG_LEVEL", "debug")
    setup_logging(logs)
    logging.getLogger("bounty_board.x").debug("fine detail")
    assert "fine detail" in _read(logs, MAIN_LOG)


def test_a_second_setup_keeps_foreign_root_handlers(logs):
    foreign = logging.NullHandler()
    logging.getLogger().addHandler(foreign)
    try:
        setup_logging(logs)
        setup_logging(logs)
        assert foreign in logging.getLogger().handlers and len(_own()) == 3
    finally:
        logging.getLogger().removeHandler(foreign)


def test_shown_warnings_are_logged(logs):
    setup_logging(logs)
    with warnings.catch_warnings():
        warnings.simplefilter("always")
        warnings.warn("x marks the spot", UserWarning, stacklevel=1)
    text = _read(logs, MAIN_LOG)
    assert "py.warnings" in text and "x marks the spot" in text


# --------------------------------------------------------------- detailed log


def test_apply_level_switches_to_debug_and_back(logs):
    setup_logging(logs)
    apply_level(True)
    assert logging.getLogger("bounty_board").level == logging.DEBUG
    logging.getLogger("bounty_board.x").debug("deep detail")
    apply_level(False)
    assert logging.getLogger("bounty_board").level == logging.INFO
    text = _read(logs, MAIN_LOG)
    assert text.index("detailed log on") < text.index("deep detail") < text.index("detailed log off")


def test_apply_level_logs_nothing_when_unchanged(logs):
    setup_logging(logs)
    apply_level(False)
    assert "detailed log" not in _read(logs, MAIN_LOG)


def test_env_level_wins_over_the_switch(logs, monkeypatch):
    monkeypatch.setenv("LOG_LEVEL", "WARNING")
    setup_logging(logs)
    apply_level(True)
    assert logging.getLogger("bounty_board").level == logging.WARNING


def test_third_parties_stay_at_warning_in_debug(logs):
    setup_logging(logs)
    apply_level(True)
    logging.getLogger("flet").debug("flet internals")
    assert "flet internals" not in _read(logs, MAIN_LOG)


def test_level_from_env(monkeypatch):
    monkeypatch.delenv("LOG_LEVEL", raising=False)
    assert logging_setup.level_from_env() is None
    monkeypatch.setenv("LOG_LEVEL", " debug ")
    assert logging_setup.level_from_env() == "DEBUG"
