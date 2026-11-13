#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:43.610716
Revised: 2026/11/13 14:04:26.134668

The one thing desktop tests ask of the harness instead of doing it as a
person would: scrolling. Flutter places a wheel turn at the real cursor's
position, so a posted wheel message can't scroll a window the cursor isn't
over, and keys don't scroll a page of fields either. Tests write ``top``,
``end`` or ``up:<pixels>`` (from where it is) to ``COMMAND_FILE`` in the data folder; the harness scrolls the
open tab's scrollable column there with Flet's own ``scroll_to`` and
deletes the file, leaving the reason in ``ERROR_FILE`` if it couldn't.
(Wheel scrolling itself is checked by the
``desktop_real`` tests.)
"""

import asyncio
import logging
from pathlib import Path

import flet as ft

logger = logging.getLogger("bounty_board.tests.remote")

COMMAND_FILE = "scroll"
ERROR_FILE = "scroll.error"
POLL_SECONDS = 0.1
_OFFSETS = {"top": 0, "end": -1}


async def serve(page: ft.Page, home: Path) -> None:
    """Carry out scroll commands until the page goes away."""
    command = home / COMMAND_FILE
    while True:
        await asyncio.sleep(POLL_SECONDS)
        if not command.exists():
            continue
        where = command.read_text(encoding="utf-8").strip()
        try:
            await _scroll(page, where)
        except (ValueError, LookupError) as ex:
            logger.error("scroll to %r failed: %s", where, ex)
            (home / ERROR_FILE).write_text(str(ex), encoding="utf-8")
        finally:
            command.unlink()


async def _scroll(page: ft.Page, where: str) -> None:
    up = where.removeprefix("up:")
    if where not in _OFFSETS and not (up != where and up.isdigit()):
        raise ValueError(f"unknown scroll target {where!r}: use one of {sorted(_OFFSETS)} or up:<pixels>")
    scrollables = list(_visible_scrollables(page.controls))
    if not scrollables:
        raise LookupError("the open tab has nothing to scroll")
    if where in _OFFSETS:
        await scrollables[0].scroll_to(offset=_OFFSETS[where])
    else:
        await scrollables[0].scroll_to(delta=-int(up))
    logger.info("scrolled the open tab to %s", where)


def _visible_scrollables(controls):
    """Scrollable columns and lists that are on screen, outermost first."""
    for control in controls:
        if not getattr(control, "visible", True):
            continue
        if isinstance(control, ft.ListView) or (isinstance(control, ft.Column) and control.scroll is not None):
            yield control
        for name in ("content", "controls"):
            child = getattr(control, name, None)
            if isinstance(child, list):
                yield from _visible_scrollables(child)
            elif isinstance(child, ft.BaseControl):
                yield from _visible_scrollables([child])
