#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 14:08:44.628101
Revised: 2026/10/10 14:08:44.628101

The harness's tray icon, driven the way the notification area drives it:
pystray's hidden window gets the icon's callback message for a left click
(the default item, Open) or a right click (the menu). The menu that opens is
a real Win32 popup menu: its items are read by label and picked with arrow
keys and Enter posted to it. The user's mouse and keyboard are never used.
"""

import ctypes
import re
import time
from ctypes import wintypes

from tests.desktop.window import DOWN, ENTER, ESCAPE

_user32 = ctypes.windll.user32
_NOTIFY = 0x0400 + 11
"""pystray's callback message (``WM_USER + 11``)."""
_LEFT_UP, _RIGHT_UP = 0x0202, 0x0205
_GET_MENU = 0x01E1
"""``MN_GETHMENU``: the menu shown by a popup menu window."""
_BY_POSITION = 0x0400
_HIGHLIGHTED = 0x0080
_KEY_DOWN, _KEY_UP = 0x0100, 0x0101
_CLASS = re.compile(r"bounty_board\d+SystemTrayIcon")
_POPUP_MENU = "#32768"

_Enum = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
_user32.SendMessageW.restype = ctypes.c_void_p
_user32.SendMessageW.argtypes = (wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)
_user32.PostMessageW.argtypes = (wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)
_user32.GetMenuItemCount.argtypes = (ctypes.c_void_p,)
_user32.GetMenuStringW.argtypes = (ctypes.c_void_p, wintypes.UINT, wintypes.LPWSTR, ctypes.c_int, wintypes.UINT)
_user32.GetMenuState.argtypes = (ctypes.c_void_p, wintypes.UINT, wintypes.UINT)


class Tray:
    def __init__(self, pid: int) -> None:
        """The tray icon of process ``pid``."""
        self._pid = pid

    def click(self) -> None:
        """A left click: pystray runs the default item."""
        self._post(_LEFT_UP)

    def menu(self) -> list[str]:
        """Right-click the icon and read the menu that opens (left open; ``choose`` or ``close_menu`` shuts it)."""
        self._post(_RIGHT_UP)
        _, menu = _open_menu()
        return [_label(menu, i) for i in range(_user32.GetMenuItemCount(menu))]

    def choose(self, label: str) -> None:
        """Right-click the icon and pick the menu item labelled ``label``, with the arrow keys and Enter."""
        labels = self.menu()
        if label not in labels:
            self.close_menu()
            raise AssertionError(f"no {label!r} in the tray menu: {labels}")
        handle, menu = _open_menu()
        target = labels.index(label)
        for _ in range(len(labels) + 1):
            if _highlighted(menu) == target:
                break
            _key(handle, DOWN)
        else:
            self.close_menu()
            raise AssertionError(f"could not move the tray menu's highlight to {label!r}")
        _key(handle, ENTER)

    def close_menu(self) -> None:
        handle, _ = _open_menu()
        _key(handle, ESCAPE)

    def _post(self, mouse_message: int) -> None:
        handles = self._handles()
        if not handles:
            raise AssertionError(f"process {self._pid} has no tray icon window")
        for handle in handles:
            _user32.PostMessageW(handle, _NOTIFY, 0, mouse_message)

    def _handles(self) -> list[int]:
        found: list[int] = []

        def visit(handle, _):
            pid = wintypes.DWORD()
            _user32.GetWindowThreadProcessId(handle, ctypes.byref(pid))
            if pid.value == self._pid and _CLASS.fullmatch(_class_name(handle)):
                found.append(handle)
            return True

        _user32.EnumWindows(_Enum(visit), 0)
        return found


def _class_name(handle: int) -> str:
    buffer = ctypes.create_unicode_buffer(256)
    _user32.GetClassNameW(handle, buffer, len(buffer))
    return buffer.value


def _label(menu: int, index: int) -> str:
    buffer = ctypes.create_unicode_buffer(256)
    _user32.GetMenuStringW(menu, index, buffer, len(buffer), _BY_POSITION)
    return buffer.value


def _highlighted(menu: int) -> int | None:
    for i in range(_user32.GetMenuItemCount(menu)):
        if _user32.GetMenuState(menu, i, _BY_POSITION) & _HIGHLIGHTED:
            return i
    return None


def _key(handle: int, key: int) -> None:
    """A key press posted to the open menu (its menu loop reads them; the real keyboard stays untouched)."""
    _user32.PostMessageW(handle, _KEY_DOWN, key, 1)
    _user32.PostMessageW(handle, _KEY_UP, key, 1 | 0xC0000000)
    time.sleep(0.15)


def _open_menu(timeout: float = 5.0) -> tuple[int, int]:
    """The visible popup menu window and its menu."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        handle = _user32.FindWindowW(_POPUP_MENU, None)
        if handle and _user32.IsWindowVisible(handle):
            menu = _user32.SendMessageW(handle, _GET_MENU, 0, 0)
            if menu:
                time.sleep(0.2)  # let it finish fading in before it is clicked
                return handle, menu
        time.sleep(0.1)
    raise AssertionError("the tray menu did not open")
