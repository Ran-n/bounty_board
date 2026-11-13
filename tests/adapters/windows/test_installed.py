#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 19:11:45.249331
Revised: 2026/11/13 19:12:00.691523

What the app shares with its installer: the mutex Setup looks for while the app runs, and the installed
version kept true in the registry after an update from inside the app, only for the installer's own copy.
"""

import ctypes
from ctypes import wintypes
from pathlib import Path

import pytest

from bounty_board.adapters.windows import installed
from bounty_board.adapters.windows.installed import RunningMark, record_version

SYNCHRONIZE = 0x00100000


class FakeRegistry:
    """A winreg stand-in holding one key's values; ``missing`` has no such key, ``refuse`` can't be written."""

    HKEY_CURRENT_USER = "HKCU"
    KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ = 1, 2, 1

    def __init__(self, values: dict[str, str] | None = None, *, missing=False, refuse=False) -> None:
        self.values = values if values is not None else {}
        self.missing, self.refuse = missing, refuse
        self.opened: list[tuple] = []

    class _Key:
        def __enter__(self):
            return self

        def __exit__(self, *exc):
            return False

    def OpenKey(self, root, path, reserved, access):  # noqa: N802 -- mirrors winreg
        self.opened.append((root, path, access))
        if self.missing:
            raise FileNotFoundError(path)
        return self._Key()

    def QueryValueEx(self, key, name):  # noqa: N802
        if name not in self.values:
            raise FileNotFoundError(name)
        return self.values[name], self.REG_SZ

    def SetValueEx(self, key, name, reserved, kind, value):  # noqa: N802
        if self.refuse:
            raise PermissionError("access denied")
        self.values[name] = value


def installed_in(folder: str) -> FakeRegistry:
    return FakeRegistry({"InstallLocation": folder, "DisplayVersion": "0.17.0"})


def test_the_uninstall_key_is_inno_setups_per_user_entry_for_the_app_id():
    assert installed.UNINSTALL_KEY == (
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{63188584-314C-4F03-89E1-750595EFA7AE}_is1"
    )


def test_an_update_of_the_installed_copy_records_its_version():
    registry = installed_in("C:\\Users\\ana\\AppData\\Local\\Programs\\Bounty Board\\")
    app = Path(r"C:\Users\ana\AppData\Local\Programs\Bounty Board\app")
    assert record_version(app, "0.18.0", registry) is True
    assert registry.values["DisplayVersion"] == "0.18.0"
    assert registry.opened == [("HKCU", installed.UNINSTALL_KEY, 3)]


@pytest.mark.parametrize("location", ["c:\\apps\\BOUNTY board", "C:\\Apps\\Bounty Board\\", "C:/Apps/Bounty Board/"])
def test_the_install_folder_is_matched_whatever_its_case_and_trailing_slash(location):
    registry = installed_in(location)
    assert record_version(Path(r"C:\Apps\Bounty Board\app"), "0.18.0", registry) is True
    assert registry.values["DisplayVersion"] == "0.18.0"


def test_a_copy_unzipped_elsewhere_leaves_the_installed_version_alone():
    registry = installed_in("C:\\Apps\\Bounty Board\\")
    assert record_version(Path(r"D:\Documents\bounty-board"), "0.18.0", registry) is False
    assert record_version(Path(r"C:\Apps\Bounty Board"), "0.18.0", registry) is False, (
        "the folder itself is not the app"
    )
    assert registry.values["DisplayVersion"] == "0.17.0"


def test_without_an_install_nothing_is_recorded(caplog):
    with caplog.at_level("DEBUG", "bounty_board.adapters.windows.installed"):
        assert record_version(Path(r"C:\Apps\Bounty Board\app"), "0.18.0", FakeRegistry(missing=True)) is False
    assert "not installed by the installer" in caplog.text


def test_an_entry_without_a_folder_is_treated_as_no_install():
    registry = FakeRegistry({"DisplayVersion": "0.17.0"})
    assert record_version(Path(r"C:\Apps\Bounty Board\app"), "0.18.0", registry) is False
    assert registry.values["DisplayVersion"] == "0.17.0"


def test_a_registry_that_refuses_the_write_is_logged_not_raised(caplog):
    registry = FakeRegistry({"InstallLocation": "C:\\Apps\\Bounty Board\\"}, refuse=True)
    with caplog.at_level("WARNING", "bounty_board.adapters.windows.installed"):
        assert record_version(Path(r"C:\Apps\Bounty Board\app"), "0.18.0", registry) is False
    assert "could not record version 0.18.0" in caplog.text and "access denied" in caplog.text


def test_the_real_registry_is_used_when_none_is_given():
    """Under a key no installer writes: the real winreg answers that nothing is installed."""
    key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{00000000-0000-0000-0000-0B0A7DB0A7D0}_is1"
    assert record_version(Path(r"C:\Apps\Bounty Board\app"), "0.18.0", key=key) is False


def mutex_exists(name: str) -> bool:
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.OpenMutexW.restype = wintypes.HANDLE
    kernel32.OpenMutexW.argtypes = (wintypes.DWORD, wintypes.BOOL, wintypes.LPCWSTR)
    kernel32.CloseHandle.argtypes = (wintypes.HANDLE,)
    handle = kernel32.OpenMutexW(SYNCHRONIZE, False, name)
    if not handle:
        return False
    kernel32.CloseHandle(handle)
    return True


def test_the_mark_exists_from_hold_to_release():
    name = "BountyBoard.Test.RunningMark"
    mark = RunningMark(name)
    assert not mutex_exists(name)
    assert mark.hold() is True and mutex_exists(name)
    assert mark.hold() is True, "holding twice keeps the one handle"
    mark.release()
    assert not mutex_exists(name)
    mark.release()  # nothing held: nothing to do


def test_two_copies_can_hold_the_mark_and_it_lasts_until_the_last_lets_go():
    name = "BountyBoard.Test.RunningMark.Shared"
    first, second = RunningMark(name), RunningMark(name)
    assert first.hold() and second.hold()
    first.release()
    assert mutex_exists(name)
    second.release()
    assert not mutex_exists(name)


def test_a_mark_windows_refuses_is_logged_and_the_app_goes_on(caplog):
    mark = RunningMark("Bad\\Name")  # a backslash is not allowed in a mutex name
    with caplog.at_level("WARNING", "bounty_board.adapters.windows.installed"):
        assert mark.hold() is False
    assert "could not create the mutex Bad\\Name" in caplog.text
    mark.release()


def test_the_default_mark_is_the_one_the_installer_looks_for():
    mark = RunningMark()
    try:
        assert mark.hold() and mutex_exists(installed.RUNNING_MUTEX)
    finally:
        mark.release()
