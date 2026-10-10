#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:03:55.391001
Revised: 2026/10/08 13:03:55.391001

Drives a real top-level window through Win32, the way a person would: the
mouse cursor, clicks, key presses and screenshots, all in window
coordinates (scaled for the window's DPI). Flutter only exposes its controls
to UI Automation while a screen reader is on, so tests look at pixels.
"""

import ctypes
import logging
import time
from ctypes import wintypes

logger = logging.getLogger("bounty_board.tests.window")

_user32 = ctypes.windll.user32
_gdi32 = ctypes.windll.gdi32
_user32.SetProcessDPIAware()

_MOUSE_DOWN, _MOUSE_UP = 0x0002, 0x0004
_KEY_UP = 0x0002
_SRCCOPY = 0x00CC0020
_RESTORE = 9
_ALT = 0x12
_ESCAPE = 0x1B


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
        """Write the shot as a 32-bit BMP (to look at when a test fails)."""
        header = _BitmapInfoHeader(ctypes.sizeof(_BitmapInfoHeader), self.width, -self.height, 1, 32, 0, 0, 0, 0, 0, 0)
        info = bytes(header)
        size = 14 + len(info) + len(self._pixels)
        with open(path, "wb") as f:
            f.write(b"BM" + size.to_bytes(4, "little") + bytes(4) + (14 + len(info)).to_bytes(4, "little"))
            f.write(info + self._pixels)

    def difference(self, other: Shot, box: tuple[int, int, int, int]) -> float:
        """Mean per-channel difference (0-255) between the two shots inside ``box`` (left, top, right, bottom)."""
        left, top, right, bottom = box
        total = count = 0
        for y in range(top, bottom, 2):
            for x in range(left, right, 2):
                total += sum(abs(a - b) for a, b in zip(self.pixel(x, y), other.pixel(x, y), strict=True))
                count += 3
        return total / count


class Window:
    def __init__(self, handle: int) -> None:
        self.handle = handle

    @classmethod
    def wait_for(cls, title: str, timeout: float = 30.0) -> Window:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            handle = _user32.FindWindowW(None, title)
            if handle and _user32.IsWindowVisible(handle):
                return cls(handle)
            time.sleep(0.25)
        raise TimeoutError(f"no visible window titled {title!r} after {timeout:.0f}s")

    @property
    def scale(self) -> float:
        return _user32.GetDpiForWindow(self.handle) / 96

    def box(self, left: int, top: int, right: int, bottom: int) -> tuple[int, int, int, int]:
        """A box in window coordinates, scaled to the screenshot's pixels."""
        return tuple(round(v * self.scale) for v in (left, top, right, bottom))

    def rect(self) -> tuple[int, int, int, int]:
        r = wintypes.RECT()
        _user32.GetWindowRect(self.handle, ctypes.byref(r))
        return r.left, r.top, r.right, r.bottom

    def to_front(self) -> None:
        _user32.ShowWindow(self.handle, _RESTORE)
        # Windows only lets the foreground app hand focus over; a tapped Alt counts as user input.
        _user32.keybd_event(_ALT, 0, 0, 0)
        _user32.keybd_event(_ALT, 0, _KEY_UP, 0)
        if not _user32.SetForegroundWindow(self.handle):
            raise RuntimeError("could not bring the window to the front")
        time.sleep(0.3)

    def move(self, x: int, y: int) -> None:
        """Put the cursor at (x, y), nudging it so Flutter sees a hover rather than a jump."""
        left, top, _, _ = self.rect()
        sx, sy = left + round(x * self.scale), top + round(y * self.scale)
        _user32.SetCursorPos(sx - 4, sy - 4)
        time.sleep(0.05)
        _user32.SetCursorPos(sx, sy)

    def click(self, x: int, y: int) -> None:
        self.move(x, y)
        time.sleep(0.1)
        _user32.mouse_event(_MOUSE_DOWN, 0, 0, 0, 0)
        time.sleep(0.05)
        _user32.mouse_event(_MOUSE_UP, 0, 0, 0, 0)

    def type(self, text: str) -> None:
        for char in text:
            vk = _user32.VkKeyScanW(ord(char)) & 0xFF
            _user32.keybd_event(vk, 0, 0, 0)
            _user32.keybd_event(vk, 0, _KEY_UP, 0)
            time.sleep(0.03)

    def escape(self) -> None:
        _user32.keybd_event(_ESCAPE, 0, 0, 0)
        _user32.keybd_event(_ESCAPE, 0, _KEY_UP, 0)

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
            if not _gdi32.BitBlt(memory, 0, 0, width, height, screen, left, top, _SRCCOPY):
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
        _user32.PostMessageW(self.handle, 0x0010, 0, 0)  # WM_CLOSE
