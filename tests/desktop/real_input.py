#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:43.530092
Revised: 2026/10/10 15:10:08.147104

The user's real mouse and keyboard, for the few things posted messages
can't show (``tests.desktop.window`` covers everything else): dragging the
window by its title bar (Windows moves it, not the app), the mouse wheel
(Flutter places it at the real cursor), bringing the window to the front,
and key chords Flutter reads from the keyboard's state.

Tests using this are marked ``desktop_real`` and only run when asked for
(``pytest -m desktop_real``), with nobody at the computer: they take over
the cursor while they run.
"""

import ctypes
import time
from ctypes import wintypes

from tests.desktop.window import Window

_user32 = ctypes.windll.user32
_MOUSE_MOVE, _MOUSE_DOWN, _MOUSE_UP, _WHEEL = 0x0001, 0x0002, 0x0004, 0x0800
_ABSOLUTE, _VIRTUAL_DESK = 0x8000, 0x4000
_DESK_LEFT, _DESK_TOP, _DESK_WIDTH, _DESK_HEIGHT = 76, 77, 78, 79
_NOTCH = 120
_KEY_UP = 0x0002
_RESTORE = 9
ALT, CONTROL = 0x12, 0x11


class RealInput:
    def __init__(self, window: Window) -> None:
        self._window = window

    def to_front(self) -> None:
        handle = self._window.handle
        _user32.ShowWindow(handle, _RESTORE)
        if _user32.GetForegroundWindow() == handle:
            return  # an Alt tap now would open the window's system menu
        # Windows only lets the foreground app hand focus over; a tapped Alt counts as user input.
        self.chord(ALT)
        _user32.SetForegroundWindow(handle)
        time.sleep(0.3)
        if _user32.GetForegroundWindow() != handle:  # SetForegroundWindow can report success and only flash the button
            raise RuntimeError("could not bring the window to the front")

    def click(self, x: int, y: int) -> None:
        self._cursor(x, y)
        time.sleep(0.1)
        _user32.mouse_event(_MOUSE_DOWN, 0, 0, 0, 0)
        time.sleep(0.05)
        _user32.mouse_event(_MOUSE_UP, 0, 0, 0, 0)

    def drag(self, start: tuple[int, int], end: tuple[int, int], steps: int = 10) -> None:
        """Press the left button at ``start``, move to ``end`` in small steps and let go (window coordinates)."""
        (x0, y0), (x1, y1) = start, end
        left, top, _, _ = self._window.rect()  # the window follows the cursor: keep to where it started
        # Moved there as input, not set: Windows hit-tests a press where the last mouse input left the cursor.
        _move(left + self._window.point(x0, y0)[0], top + self._window.point(x0, y0)[1])
        time.sleep(0.1)
        _user32.mouse_event(_MOUSE_DOWN, 0, 0, 0, 0)
        time.sleep(0.1)
        for i in range(1, steps + 1):
            time.sleep(0.03)
            sx, sy = self._window.point(x0 + (x1 - x0) * i // steps, y0 + (y1 - y0) * i // steps)
            _move(left + sx, top + sy)
        time.sleep(0.2)
        _user32.mouse_event(_MOUSE_UP, 0, 0, 0, 0)

    def wheel(self, x: int, y: int, notches: int) -> None:
        """Turn the wheel over (x, y): positive notches scroll down."""
        self._cursor(x, y)
        time.sleep(0.1)
        for _ in range(abs(notches)):
            _user32.mouse_event(_WHEEL, 0, 0, -_NOTCH if notches > 0 else _NOTCH, 0)
            time.sleep(0.05)

    def chord(self, *keys: int) -> None:
        """Press ``keys`` together (such as Ctrl+A), then let them go in reverse order."""
        # Flutter reads the scan code, not the virtual key: without one the press is an unknown key.
        for key in keys:
            _user32.keybd_event(key, _user32.MapVirtualKeyW(key, 0), 0, 0)
        for key in reversed(keys):
            _user32.keybd_event(key, _user32.MapVirtualKeyW(key, 0), _KEY_UP, 0)
        time.sleep(0.05)

    def _cursor(self, x: int, y: int) -> None:
        left, top, _, _ = self._window.rect()
        sx, sy = self._window.point(x, y)
        _user32.SetCursorPos(left + sx, top + sy)


def _move(x: int, y: int) -> None:
    """Move the cursor to screen (x, y) as mouse input; Windows' title-bar move loop only ends on real moves.

    A normalised move can land a pixel off on a multi-monitor desktop, so small relative moves then correct it.
    """
    left, top = _user32.GetSystemMetrics(_DESK_LEFT), _user32.GetSystemMetrics(_DESK_TOP)
    width, height = _user32.GetSystemMetrics(_DESK_WIDTH), _user32.GetSystemMetrics(_DESK_HEIGHT)
    nx, ny = (x - left) * 65535 // (width - 1), (y - top) * 65535 // (height - 1)
    _user32.mouse_event(_MOUSE_MOVE | _ABSOLUTE | _VIRTUAL_DESK, nx, ny, 0, 0)
    at = wintypes.POINT()
    for _ in range(3):
        time.sleep(0.01)
        _user32.GetCursorPos(ctypes.byref(at))
        if (at.x, at.y) == (x, y):
            return
        _user32.mouse_event(_MOUSE_MOVE, x - at.x, y - at.y, 0, 0)
    raise RuntimeError(f"the cursor stopped at ({at.x}, {at.y}), not ({x}, {y})")
