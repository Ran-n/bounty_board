#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:15.625867
Revised: 2026/10/04 16:56:04.925930
"""

import socket
import sys
import threading

import pytest

from bounty_board.adapters.windows.autostart import RUN_KEY, VALUE_NAME, RegistryAutostart, launch_command
from bounty_board.adapters.windows.icon import draw_icon, write_ico
from bounty_board.adapters.windows.single_instance import SingleInstance


class FakeRegistry:
    HKEY_CURRENT_USER = "HKCU"
    KEY_SET_VALUE = 2
    REG_SZ = 1

    def __init__(self) -> None:
        self.values: dict[str, str] = {}

    class _Key:
        def __enter__(self):
            return self

        def __exit__(self, *exc):
            return False

    def OpenKey(self, root, path, *args):  # noqa: N802 -- mirrors winreg
        assert (root, path) == ("HKCU", RUN_KEY)
        return self._Key()

    def QueryValueEx(self, key, name):  # noqa: N802
        if name not in self.values:
            raise FileNotFoundError(name)
        return self.values[name], self.REG_SZ

    def SetValueEx(self, key, name, reserved, kind, value):  # noqa: N802
        self.values[name] = value

    def DeleteValue(self, key, name):  # noqa: N802
        if name not in self.values:
            raise FileNotFoundError(name)
        del self.values[name]


def test_autostart_enable_disable():
    reg = FakeRegistry()
    auto = RegistryAutostart(reg, command='"app.exe" --minimized')
    assert not auto.is_enabled()
    auto.enable()
    assert reg.values[VALUE_NAME] == '"app.exe" --minimized' and auto.is_enabled()
    auto.disable()
    assert not auto.is_enabled()
    auto.disable()  # already gone: no error


def test_autostart_stale_command_is_not_enabled():
    reg = FakeRegistry()
    reg.values[VALUE_NAME] = '"old.exe" --minimized'
    assert not RegistryAutostart(reg, command='"new.exe" --minimized').is_enabled()


def test_launch_command_runs_minimized_module():
    command = launch_command()
    assert command.endswith("--minimized") and ("-m bounty_board" in command or getattr(sys, "frozen", False))


def test_single_instance_lock_and_show(tmp_path):
    first, second = SingleInstance(tmp_path / "x.lock"), SingleInstance(tmp_path / "x.lock")
    shown = threading.Event()
    assert first.acquire()
    first.listen(shown.set)
    try:
        assert not second.acquire()
        assert second.ask_existing_to_show()
        assert shown.wait(3)
    finally:
        first.release()
    assert second.acquire()
    second.release()


def test_ask_existing_without_listener_fails_cleanly(tmp_path):
    assert not SingleInstance(tmp_path / "y.lock").ask_existing_to_show()


def test_unknown_message_is_ignored(tmp_path):
    instance = SingleInstance(tmp_path / "z.lock")
    shown = threading.Event()
    assert instance.acquire()
    instance.listen(shown.set)
    try:
        port = int((tmp_path / "z.port").read_text(encoding="ascii"))
        with socket.create_connection(("127.0.0.1", port), timeout=3) as conn:
            conn.sendall(b"hello\n")
        assert not shown.wait(0.5)
    finally:
        instance.release()


def test_icon_drawing(tmp_path):
    image = draw_icon(32)
    assert image.size == (32, 32) and image.getpixel((16, 16))[3] == 255
    assert write_ico(tmp_path / "i.ico").stat().st_size > 0


@pytest.mark.skipif(sys.platform != "win32", reason="real registry access")
def test_registry_autostart_constructs_with_winreg():
    assert isinstance(RegistryAutostart(command="x").is_enabled(), bool)
