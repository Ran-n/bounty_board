#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.454365
Revised: 2026/11/15 00:17:52.900634

Save Regionals as an .ics file the user picks.
"""

import logging
from pathlib import Path

import flet as ft

from bounty_board.application.board import Board, RegionalView
from bounty_board.application.failures import os_failure_text
from bounty_board.i18n import t, tn
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui, unexpected_text

logger = logging.getLogger("bounty_board.ui.calendar_export")
WRITE_THREAD = "bounty-board-calendar-write"


def export_calendar(page: ft.Page, board: Board, views: list[RegionalView], file_name: str) -> None:
    dated = [v for v in views if v.span is not None]
    if not dated:
        tk.show_message(page, t("calendar.nothing"), error=True)
        return

    async def pick_and_save() -> None:
        path = await ft.FilePicker().save_file(
            dialog_title=t("calendar.save_title"),
            file_name=file_name,
            file_type=ft.FilePickerFileType.CUSTOM,
            allowed_extensions=["ics"],
        )
        if not path:
            return
        target = Path(path).with_suffix(".ics")
        run_off_ui(
            page,
            WRITE_THREAD,
            lambda: target.write_text(board.calendar(dated), encoding="utf-8", newline=""),
            lambda _, error: _written(page, target, len(dated), error),
            expected=(OSError,),
            label=f"writing {target}",
        )

    page.run_task(pick_and_save)


def _written(page: ft.Page, target: Path, events: int, error: Exception | None) -> None:
    """On the page's loop: say the file was saved, or why it was not."""
    if error is None:
        logger.info("exported %d regional(s) to %s", events, target)
        tk.show_message(page, t("calendar.saved", events=tn("count.events", events), name=target.name))
    elif isinstance(error, OSError):  # logged as a warning by the worker
        tk.show_message(page, t("calendar.save_failed", name=target.name, error=os_failure_text(error)), error=True)
    else:
        tk.show_message(page, unexpected_text(error), error=True)
