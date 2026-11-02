#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:20.691945
Revised: 2026/11/02 08:41:11.930073

The screens that are plugged in right now, so a remembered window position that was on a monitor since
unplugged is not restored off-screen. Flet 0.85 does not expose its screens; Windows does.
"""

import ctypes
import logging
from collections.abc import Callable
from ctypes import wintypes
from dataclasses import dataclass

logger = logging.getLogger("bounty_board.ui.monitors")

MIN_VISIBLE_SHARE = 0.5
"""Share of the window that must lie on some screen for its remembered position to be used."""


@dataclass(frozen=True)
class Screen:
    left: int
    top: int
    right: int
    bottom: int


type Monitors = Callable[[], list[Screen]]
"""Lists the connected screens; an empty list means they could not be found out."""


PER_MONITOR_AWARE_V2 = -4
"""``DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2``: monitor rectangles in real pixels, each monitor's own scale."""
EFFECTIVE_DPI = 0
"""``MDT_EFFECTIVE_DPI``: the scale Windows' display settings give the monitor."""
BASE_DPI = 96


def logical(rect: Screen, dpi: int) -> Screen:
    """A monitor's rectangle in the window's logical pixels: Flutter's window position is the real pixel position
    divided by the scale of the monitor the window is on."""
    scale = (dpi or BASE_DPI) / BASE_DPI
    return Screen(*(round(v / scale) for v in (rect.left, rect.top, rect.right, rect.bottom)))


def connected_monitors() -> list[Screen]:
    """The whole rectangle of every connected monitor in logical pixels, or ``[]`` (logged) when Windows cannot
    say. They are read per monitor DPI aware, so a monitor scaled differently from the main one is measured
    in its own scale, as the window's position is."""
    screens: list[Screen] = []
    try:
        user32 = ctypes.windll.user32
        shcore = ctypes.windll.shcore
        callback_type = ctypes.WINFUNCTYPE(
            wintypes.BOOL, wintypes.HMONITOR, wintypes.HDC, ctypes.POINTER(wintypes.RECT), wintypes.LPARAM
        )
        # Handles are pointer-sized: without these, ctypes passes them as 32-bit ints and they overflow.
        user32.SetThreadDpiAwarenessContext.argtypes = [ctypes.c_void_p]
        user32.SetThreadDpiAwarenessContext.restype = ctypes.c_void_p
        shcore.GetDpiForMonitor.argtypes = [
            wintypes.HMONITOR,
            ctypes.c_int,
            ctypes.POINTER(wintypes.UINT),
            ctypes.POINTER(wintypes.UINT),
        ]
        shcore.GetDpiForMonitor.restype = ctypes.c_long

        def collect(monitor, _dc, rect, _data) -> bool:
            r = rect.contents
            dpi_x, dpi_y = wintypes.UINT(), wintypes.UINT()
            if shcore.GetDpiForMonitor(monitor, EFFECTIVE_DPI, ctypes.byref(dpi_x), ctypes.byref(dpi_y)) != 0:
                dpi_x.value = BASE_DPI  # S_OK is 0; otherwise measure it unscaled
            screens.append(logical(Screen(r.left, r.top, r.right, r.bottom), dpi_x.value))
            return True

        before = user32.SetThreadDpiAwarenessContext(PER_MONITOR_AWARE_V2)
        try:
            listed = user32.EnumDisplayMonitors(None, None, callback_type(collect), 0)
        finally:
            if before:
                user32.SetThreadDpiAwarenessContext(before)
        if not listed:
            logger.warning("could not list the monitors")
            return []
    except (AttributeError, OSError) as ex:  # not Windows, or user32/shcore unavailable
        logger.warning("could not list the monitors: %s", ex)
        return []
    return screens


def is_on_screen(left: float, top: float, width: float, height: float, screens: list[Screen]) -> bool:
    """Whether at least ``MIN_VISIBLE_SHARE`` of the window lies on the screens."""
    area = max(width, 1) * max(height, 1)
    shown = 0.0
    for s in screens:
        across = min(left + width, s.right) - max(left, s.left)
        down = min(top + height, s.bottom) - max(top, s.top)
        if across > 0 and down > 0:
            shown += across * down
    return shown / area >= MIN_VISIBLE_SHARE
