#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.454365
Revised: 2026/10/04 16:56:04.027710

Save Regionals as an .ics file the user picks.
"""

import logging
from pathlib import Path

import flet as ft

from bounty_board.application.board import Board, RegionalView
from bounty_board.ui import toolkit as tk

logger = logging.getLogger("bounty_board.ui.calendar_export")


def export_calendar(page: ft.Page, board: Board, views: list[RegionalView], file_name: str) -> None:
    dated = [v for v in views if v.span is not None]
    if not dated:
        tk.show_message(page, "Nothing to export: no dated Regionals in this list.", error=True)
        return

    async def pick_and_save() -> None:
        path = await ft.FilePicker().save_file(
            dialog_title="Save calendar file",
            file_name=file_name,
            file_type=ft.FilePickerFileType.CUSTOM,
            allowed_extensions=["ics"],
        )
        if not path:
            return
        target = Path(path).with_suffix(".ics")
        try:
            target.write_text(board.calendar(dated), encoding="utf-8", newline="")
        except OSError as ex:
            logger.error("writing %s failed: %s", target, ex)
            tk.show_message(page, f"Could not save {target.name}: {ex}", error=True)
            return
        logger.info("exported %d regional(s) to %s", len(dated), target)
        tk.show_message(page, f"Saved {len(dated)} event(s) to {target.name}. Open it to add them to your calendar.")

    page.run_task(pick_and_save)
