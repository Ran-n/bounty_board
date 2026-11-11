#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:03:55.391001
Revised: 2026/11/11 17:09:36.234689

Drives a real top-level window through Win32 without touching the user's
mouse or keyboard: clicks, hovers, wheel turns and key presses are posted as
window messages straight to the Flutter view (the same messages Windows
would send it; Flutter reads a wheel turn's position from the real cursor,
so scrolling goes through ``tests.desktop.remote``), and screenshots are taken with ``PrintWindow``, so they show
the window even when something covers it. All positions are window
coordinates, scaled for the window's DPI. Flutter only exposes its controls
to UI Automation while a screen reader is on, so tests look at pixels.

What only real input can show (title-bar drags, the wheel, key chords) lives in
``tests.desktop.real_input``.
"""

import ctypes
import logging
import time
from collections.abc import Callable
from ctypes import wintypes
from typing import Self

from PIL import Image

logger = logging.getLogger("bounty_board.tests.window")

_user32 = ctypes.windll.user32
_gdi32 = ctypes.windll.gdi32
_user32.SetProcessDPIAware()

_MOUSE_MOVE, _LEFT_DOWN, _LEFT_UP, _MOUSE_LEAVE = 0x0200, 0x0201, 0x0202, 0x02A3
_KEY_DOWN, _KEY_UP, _CHAR = 0x0100, 0x0101, 0x0102
_LEFT_BUTTON = 0x0001
_FULL_CONTENT = 2
_CLOSE = 0x0010
_GET_ICON, _ABORT_IF_HUNG = 0x007F, 0x0002
_FLUTTER_VIEW = "FLUTTERVIEW"
BACKSPACE, ENTER, ESCAPE, LEFT, RIGHT, DOWN = 0x08, 0x0D, 0x1B, 0x25, 0x27, 0x28
_VK_TO_SCAN, _VK_TO_CHAR = 0, 2
_EXTENDED = 1 << 24
_EXTENDED_KEYS = frozenset(range(0x21, 0x29)) | {0x2D, 0x2E}
"""Page Up/Down, End, Home, the arrows, Insert and Delete: keys a real keyboard sends with the extended flag;
without it Flutter reads them as the number pad's ("Numpad 6" for Right)."""

_Enum = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
_user32.PostMessageW.argtypes = (wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)
_user32.SendMessageTimeoutW.argtypes = (
    wintypes.HWND,
    wintypes.UINT,
    wintypes.WPARAM,
    wintypes.LPARAM,
    wintypes.UINT,
    wintypes.UINT,
    ctypes.POINTER(ctypes.c_size_t),
)


class _BitmapInfoHeader(ctypes.Structure):
    _fields_ = [
        ("biSize", wintypes.DWORD),
        ("biWidth", wintypes.LONG),
        ("biHeight", wintypes.LONG),
        ("biPlanes", wintypes.WORD),
        ("biBitCount", wintypes.WORD),
        ("biCompression", wintypes.DWORD),
        ("biSizeImage", wintypes.DWORD),
        ("biXPelsPerMeter", wintypes.LONG),
        ("biYPelsPerMeter", wintypes.LONG),
        ("biClrUsed", wintypes.DWORD),
        ("biClrImportant", wintypes.DWORD),
    ]


class Shot:
    """A screenshot: BGRA bytes, top row first."""

    def __init__(self, width: int, height: int, pixels: bytes) -> None:
        self.width, self.height, self._pixels = width, height, pixels

    def pixel(self, x: int, y: int) -> tuple[int, int, int]:
        i = (y * self.width + x) * 4
        b, g, r = self._pixels[i : i + 3]
        return r, g, b

    def save(self, path) -> None:
        """Write the shot as a PNG (to look at when a test fails)."""
        Image.frombuffer("RGBA", (self.width, self.height), self._pixels, "raw", "BGRA", 0, 1).convert("RGB").save(path)

    def count(self, box: tuple[int, int, int, int], match: Callable[[tuple[int, int, int]], bool]) -> int:
        """How many pixels inside ``box`` (left, top, right, bottom) ``match``."""
        left, top, right, bottom = box
        return sum(1 for y in range(top, bottom) for x in range(left, right) if match(self.pixel(x, y)))

    def changed_share(self, other: Self, box: tuple[int, int, int, int]) -> float:
        """Percentage of pixels inside ``box`` that look different in the two shots (small shifts in tone ignored)."""
        _same_size(self, other)
        left, top, right, bottom = box
        changed = count = 0
        for y in range(top, bottom, 2):
            for x in range(left, right, 2):
                a, b = self.pixel(x, y), other.pixel(x, y)
                changed += sum(abs(p - q) for p, q in zip(a, b, strict=True)) > 40
                count += 1
        return 100 * changed / count

    def difference(self, other: Self, box: tuple[int, int, int, int]) -> float:
        """Mean per-channel difference (0-255) between the two shots inside ``box`` (left, top, right, bottom)."""
        _same_size(self, other)
        left, top, right, bottom = box
        total = count = 0
        for y in range(top, bottom, 2):
            for x in range(left, right, 2):
                total += sum(abs(a - b) for a, b in zip(self.pixel(x, y), other.pixel(x, y), strict=True))
                count += 3
        return total / count


def _same_size(a: Shot, b: Shot) -> None:
    if (a.width, a.height) != (b.width, b.height):
        raise AssertionError(f"shots of different sizes: {a.width}x{a.height} and {b.width}x{b.height}")


class Window:
    def __init__(self, handle: int) -> None:
        self.handle = handle
        self._view: int | None = None

    @classmethod
    def wait_for(cls, title: str, timeout: float = 30.0) -> Self:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            found = cls.find(title)
            if found is not None and found.visible:
                return found
            time.sleep(0.25)
        raise TimeoutError(f"no visible window titled {title!r} after {timeout:.0f}s")

    @classmethod
    def find(cls, title: str) -> Self | None:
        """The top-level window titled ``title``, shown or hidden."""
        handle = _user32.FindWindowW(None, title)
        return cls(handle) if handle else None

    @property
    def scale(self) -> float:
        return _user32.GetDpiForWindow(self.handle) / 96

    def box(self, left: int, top: int, right: int, bottom: int) -> tuple[int, int, int, int]:
        """A box in window coordinates, scaled to the screenshot's pixels."""
        return tuple(round(v * self.scale) for v in (left, top, right, bottom))

    def point(self, x: int, y: int) -> tuple[int, int]:
        """A point in window coordinates, scaled to the screenshot's pixels."""
        return round(x * self.scale), round(y * self.scale)

    def rect(self) -> tuple[int, int, int, int]:
        r = wintypes.RECT()
        _user32.GetWindowRect(self.handle, ctypes.byref(r))
        return r.left, r.top, r.right, r.bottom

    @property
    def exists(self) -> bool:
        return bool(_user32.IsWindow(self.handle))

    @property
    def visible(self) -> bool:
        return bool(_user32.IsWindowVisible(self.handle))

    def icon(self, big: bool) -> int:
        """The icon set on the window (the taskbar's when ``big``, the title bar's otherwise); 0 when none was set."""
        result = ctypes.c_size_t()
        if not _user32.SendMessageTimeoutW(
            self.handle, _GET_ICON, int(big), 0, _ABORT_IF_HUNG, 2000, ctypes.byref(result)
        ):
            raise TimeoutError("the window did not answer WM_GETICON")
        return result.value

    def move(self, x: int, y: int) -> None:
        """Hover over (x, y)."""
        self._post(_MOUSE_MOVE, 0, self._client(x, y))
        time.sleep(0.05)

    def leave(self) -> None:
        """The pointer leaves the window (hover effects and tooltips end)."""
        self._post(_MOUSE_LEAVE, 0, 0)
        time.sleep(0.05)

    def click(self, x: int, y: int) -> None:
        where = self._client(x, y)
        self._post(_MOUSE_MOVE, 0, where)
        time.sleep(0.05)
        self._post(_LEFT_DOWN, _LEFT_BUTTON, where)
        time.sleep(0.05)
        self._post(_LEFT_UP, 0, where)
        time.sleep(0.1)

    def type(self, text: str) -> None:
        """Type ``text`` into the focused field, a character at a time."""
        for char in text:
            self._post(_CHAR, ord(char), 1)
            time.sleep(0.03)
        time.sleep(0.4)  # posted characters queue up faster than a person types: let the field catch up

    def press(self, key: int) -> None:
        """Press and release one key (``ESCAPE``, ``ENTER``, ``BACKSPACE``, ``LEFT``...).

        A key that types a character is followed by that character, as Windows' ``TranslateMessage`` does:
        Flutter holds such a key back until its character arrives.
        """
        scan = _user32.MapVirtualKeyW(key, _VK_TO_SCAN) << 16 | (_EXTENDED if key in _EXTENDED_KEYS else 0)
        char = _user32.MapVirtualKeyW(key, _VK_TO_CHAR)
        self._post(_KEY_DOWN, key, 1 | scan)
        if char:
            self._post(_CHAR, char, 1 | scan)
        self._post(_KEY_UP, key, 1 | scan | 0xC0000000)
        time.sleep(0.05)

    def escape(self) -> None:
        self.press(ESCAPE)

    def clear_field(self, length: int = 40) -> None:
        """Delete up to ``length`` characters before the caret in the focused text field (after typing: all of it)."""
        for _ in range(length):
            self.press(BACKSPACE)

    def shot(self, settle: float = 0.8) -> Shot:
        """Screenshot of the window after ``settle`` seconds (menus and tooltips animate in)."""
        time.sleep(settle)
        left, top, right, bottom = self.rect()
        width, height = right - left, bottom - top
        screen = _user32.GetDC(0)
        memory = _gdi32.CreateCompatibleDC(screen)
        bitmap = _gdi32.CreateCompatibleBitmap(screen, width, height)
        try:
            _gdi32.SelectObject(memory, bitmap)
            # The window's own pixels, even where another window covers it.
            if not _user32.PrintWindow(self.handle, memory, _FULL_CONTENT):
                raise ctypes.WinError()
            header = _BitmapInfoHeader(ctypes.sizeof(_BitmapInfoHeader), width, -height, 1, 32, 0, 0, 0, 0, 0, 0)
            buffer = ctypes.create_string_buffer(width * height * 4)
            if not _gdi32.GetDIBits(memory, bitmap, 0, height, buffer, ctypes.byref(header), 0):
                raise ctypes.WinError()
        finally:
            _gdi32.DeleteObject(bitmap)
            _gdi32.DeleteDC(memory)
            _user32.ReleaseDC(0, screen)
        return Shot(width, height, buffer.raw)

    def close(self) -> None:
        """The title bar's close button, as far as the app can tell."""
        _user32.PostMessageW(self.handle, _CLOSE, 0, 0)

    def _client(self, x: int, y: int) -> int:
        """Window coordinates as the Flutter view's client coordinates, packed for a mouse message."""
        left, top, _, _ = self.rect()
        sx, sy = self.point(x, y)
        point = wintypes.POINT(left + sx, top + sy)
        _user32.ScreenToClient(self.view, ctypes.byref(point))
        return _pack(point.x, point.y)

    @property
    def view(self) -> int:
        """The child window Flutter draws in and reads input from."""
        if self._view is None or not _user32.IsWindow(self._view):
            found: list[int] = []

            def visit(handle, _):
                buffer = ctypes.create_unicode_buffer(64)
                _user32.GetClassNameW(handle, buffer, len(buffer))
                if buffer.value == _FLUTTER_VIEW:
                    found.append(handle)
                return True

            _user32.EnumChildWindows(self.handle, _Enum(visit), 0)
            if not found:
                raise RuntimeError("the window has no Flutter view")
            self._view = found[0]
        return self._view

    def _post(self, message: int, wparam: int, lparam: int) -> None:
        if not _user32.PostMessageW(self.view, message, wparam, lparam):
            raise ctypes.WinError()


def _pack(x: int, y: int) -> int:
    return ((y & 0xFFFF) << 16) | (x & 0xFFFF)
