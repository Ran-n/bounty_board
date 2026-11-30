#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:15.625867
Revised: 2026/11/15 00:18:13.114444
"""

import ctypes
import importlib.util
import logging
import os
import socket
import sys
import threading
from ctypes import wintypes
from pathlib import Path
from types import SimpleNamespace

import pytest

from bounty_board.adapters.windows import single_instance
from bounty_board.adapters.windows.autostart import RUN_KEY, VALUE_NAME, RegistryAutostart, launch_command
from bounty_board.adapters.windows.browsers import CLIENTS_KEY, DETACHED, RegistryBrowsers, executable
from bounty_board.adapters.windows.icon import draw_icon, draw_tray_icon, write_ico
from bounty_board.adapters.windows.self_launch import app_argv
from bounty_board.adapters.windows.single_instance import SingleInstance
from bounty_board.adapters.windows.tray import TrayIcon
from bounty_board.application.ports.browsers import BrowserLaunchError, InstalledBrowser
from bounty_board.i18n import choose, t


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
    assert command.endswith("--minimized") and "-m bounty_board" in command


def test_app_argv_from_source_runs_the_module(monkeypatch, tmp_path):
    python = tmp_path / "python.exe"
    python.touch()
    monkeypatch.delattr(sys, "frozen", raising=False)
    monkeypatch.setattr(sys, "executable", str(python))
    assert app_argv("--x") == [str(python), "-m", "bounty_board", "--x"]
    (tmp_path / "pythonw.exe").touch()  # no console window when there is one
    assert app_argv("--x") == [str(tmp_path / "pythonw.exe"), "-m", "bounty_board", "--x"]


def packaged_at(folder: Path, monkeypatch) -> Path:
    """Run as the Flet build does: its executable beside the bundled Python, ``sys.executable`` being it."""
    host = folder / "bounty-board.exe"
    host.write_bytes(b"")
    monkeypatch.setattr(sys, "base_prefix", str(folder))
    monkeypatch.setattr(sys, "executable", str(host))
    return host


def command_line_args(command: str) -> list[str]:
    """``command`` split the way Windows splits it for the program it starts."""
    shell32 = ctypes.WinDLL("shell32")
    shell32.CommandLineToArgvW.restype = ctypes.POINTER(wintypes.LPWSTR)
    shell32.CommandLineToArgvW.argtypes = [wintypes.LPCWSTR, ctypes.POINTER(ctypes.c_int)]
    count = ctypes.c_int()
    argv = shell32.CommandLineToArgvW(command, ctypes.byref(count))
    try:
        return [argv[i] for i in range(count.value)]
    finally:
        ctypes.windll.kernel32.LocalFree(argv)


@pytest.mark.regression
def test_app_argv_when_packaged_runs_the_shipped_interpreter(monkeypatch, tmp_path):
    """The built executable read ``--tcg-plus-sign-in`` as a Flet server's address: no sign-in window opened."""
    packaged_at(tmp_path, monkeypatch)
    assert app_argv("--x") == [str(tmp_path / "pythonw.exe"), "-m", "bounty_board", "--x"]


@pytest.mark.regression
def test_start_at_logon_when_packaged_starts_the_executable_minimized_without_arguments(monkeypatch, tmp_path):
    """The built executable can't take ``--minimized``: the shipped interpreter starts it with the flag set."""
    folder = tmp_path / "Bounty Board"  # a space, as under Program Files
    folder.mkdir()
    host = packaged_at(folder, monkeypatch)
    exe, flag, code = command_line_args(launch_command())
    assert (exe, flag) == (str(folder / "pythonw.exe"), "-c")
    started = []
    monkeypatch.setenv("BOUNTY_BOARD_MINIMIZED", "0")  # so monkeypatch takes out what the launcher sets
    monkeypatch.setattr("subprocess.Popen", lambda args: started.append((args, os.environ["BOUNTY_BOARD_MINIMIZED"])))
    exec(compile(code, "<start at logon>", "exec"), {})
    assert started == [([str(host)], "1")]


@pytest.mark.regression
def test_start_at_logon_survives_an_apostrophe_in_the_install_path(monkeypatch, tmp_path):
    """With an apostrophe in the install folder (a user named O'Brien) the launcher's string ended early: a
    SyntaxError at every logon, while the setting still showed as on."""
    folder = tmp_path / "O'Brien" / "Bounty Board"
    folder.mkdir(parents=True)
    host = packaged_at(folder, monkeypatch)
    exe, flag, code = command_line_args(launch_command())
    assert (exe, flag) == (str(folder / "pythonw.exe"), "-c")
    started = []
    monkeypatch.setenv("BOUNTY_BOARD_MINIMIZED", "0")
    monkeypatch.setattr("subprocess.Popen", lambda args: started.append(args))
    exec(compile(code, "<start at logon>", "exec"), {})
    assert started == [[str(host)]]


def test_the_start_at_logon_command_keeps_its_saved_shape_for_ordinary_paths(monkeypatch, tmp_path):
    """Run keys saved by earlier versions must still count as enabled."""
    host = packaged_at(tmp_path, monkeypatch)
    assert f"subprocess.Popen([r'{host}'])" in launch_command()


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


@pytest.mark.regression
def test_a_silent_connection_does_not_block_the_next_launch(tmp_path, monkeypatch):
    """A connection that never sent anything used to hold the listener, so a second launch was never shown."""
    monkeypatch.setattr(single_instance, "READ_TIMEOUT_S", 0.2)
    first, second = SingleInstance(tmp_path / "s.lock"), SingleInstance(tmp_path / "s.lock")
    shown = threading.Event()
    assert first.acquire()
    first.listen(shown.set)
    try:
        port = int((tmp_path / "s.port").read_text(encoding="ascii"))
        with socket.create_connection(("127.0.0.1", port), timeout=3):
            assert second.ask_existing_to_show()
            assert shown.wait(3)
    finally:
        first.release()


def test_icon_drawing(tmp_path):
    image = draw_icon(32)
    assert image.size == (32, 32) and image.getpixel((16, 16))[3] == 255
    assert write_ico(tmp_path / "i.ico").stat().st_size > 0


@pytest.mark.parametrize("size", [256, 128, 96, 64, 48, 32, 24, 16])
def test_icon_draws_every_ico_size_with_an_opaque_centre(size):
    image = draw_icon(size)
    assert image.size == (size, size) and image.mode == "RGBA"
    assert image.getpixel((size // 2, size // 2))[3] == 255
    assert image.getpixel((0, size - 1))[3] < 255  # the corners stay transparent around the poster


def test_tray_icon_is_the_simplified_design_at_any_size():
    assert draw_tray_icon().size == (32, 32)
    assert draw_tray_icon(32).tobytes() != draw_icon(32).tobytes()  # no bones or pin, unlike the 32 px window frame
    assert draw_tray_icon(16).tobytes() == draw_icon(16).tobytes()


def test_icon_is_the_same_on_every_run():
    assert draw_icon(128).tobytes() == draw_icon(128).tobytes()


@pytest.mark.skipif(sys.platform != "win32", reason="real registry access")
def test_registry_autostart_uses_the_real_registry_unless_given_one():
    import winreg

    assert RegistryAutostart(command="x")._reg is winreg  # only wired: the user's Run key is never read here


class FakeBrowserRegistry:
    """A winreg stand-in holding StartMenuInternet trees: {hive: {key: (display name, open command)}}."""

    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE = "HKCU", "HKLM"

    def __init__(self, hives, broken=()) -> None:
        self.hives = hives
        self.broken = set(broken)

    class _Key:
        def __init__(self, path):
            self.path = path

        def __enter__(self):
            return self

        def __exit__(self, *exc):
            return False

    def OpenKey(self, parent, sub):  # noqa: N802 -- mirrors winreg
        if isinstance(parent, str):
            if parent in self.broken:
                raise PermissionError("access denied")
            if parent not in self.hives or sub != CLIENTS_KEY:
                raise FileNotFoundError(sub)
            return self._Key((parent,))
        path = (*parent.path, sub)
        entries = self.hives[path[0]]
        if len(path) == 2 and sub in entries:
            return self._Key(path)
        if len(path) == 3 and sub == r"shell\open\command" and entries[path[1]][1] is not None:
            return self._Key(path)
        raise FileNotFoundError(sub)

    def EnumKey(self, key, index):  # noqa: N802
        names = list(self.hives[key.path[0]])
        if index >= len(names):
            raise OSError("no more items")
        return names[index]

    def QueryValueEx(self, key, name):  # noqa: N802
        name_value, command = self.hives[key.path[0]][key.path[1]]
        value = command if len(key.path) == 3 else name_value
        if value is None:
            raise FileNotFoundError(name)
        return value, 1


def exe(tmp_path, name):
    path = tmp_path / name
    path.write_text("")
    return path


def test_browsers_lists_both_hives_with_their_names(tmp_path):
    ff, gc = exe(tmp_path, "firefox.exe"), exe(tmp_path, "chrome.exe")
    reg = FakeBrowserRegistry({
        "HKCU": {"FIREFOX.EXE": ("Firefox", f'"{ff}" -osint -url "%1"')},
        "HKLM": {"Google Chrome": ("Google Chrome", f"{gc} -- %1")},
    })
    found = RegistryBrowsers(reg).installed()
    assert found == [
        InstalledBrowser("FIREFOX.EXE", "Firefox", ff),
        InstalledBrowser("Google Chrome", "Google Chrome", gc),
    ]


def test_browsers_the_same_key_in_both_hives_is_listed_once_from_hkcu(tmp_path):
    mine, shared = exe(tmp_path, "mine.exe"), exe(tmp_path, "shared.exe")
    reg = FakeBrowserRegistry({
        "HKCU": {"Brave": ("Brave (mine)", f'"{mine}"')},
        "HKLM": {"Brave": ("Brave", f'"{shared}"')},
    })
    assert RegistryBrowsers(reg).installed() == [InstalledBrowser("Brave", "Brave (mine)", mine)]


def test_browsers_name_falls_back_to_the_key(tmp_path):
    ff = exe(tmp_path, "firefox.exe")
    reg = FakeBrowserRegistry({"HKCU": {"FIREFOX.EXE": (None, f'"{ff}"')}})
    assert RegistryBrowsers(reg).installed()[0].name == "FIREFOX.EXE"


def test_open_commands_quoted_and_unquoted():
    assert executable(r'"C:\x\firefox.exe" -osint -url "%1"') == Path(r"C:\x\firefox.exe")
    assert executable(r"C:\x\chrome.exe -- %1") == Path(r"C:\x\chrome.exe")
    assert executable(r"C:\Program Files\x\Edge.EXE --single-argument %1") == Path(r"C:\Program Files\x\Edge.EXE")
    assert executable("rundll32 url.dll,%1") is None
    assert executable('"') is None and executable("") is None


def test_browsers_skips_entries_without_a_usable_command(tmp_path):
    ok = exe(tmp_path, "ok.exe")
    reg = FakeBrowserRegistry({
        "HKCU": {
            "NoCommand": ("No command", None),
            "Garbled": ("Garbled", "not a program"),
            "Gone": ("Gone", f'"{tmp_path / "gone.exe"}"'),
            "Ok": ("Ok", f'"{ok}"'),
        }
    })
    assert [b.key for b in RegistryBrowsers(reg).installed()] == ["Ok"]


def test_browsers_an_unreadable_hive_is_treated_as_empty(tmp_path, caplog):
    gc = exe(tmp_path, "chrome.exe")
    reg = FakeBrowserRegistry({"HKLM": {"Google Chrome": ("Google Chrome", f'"{gc}"')}}, broken={"HKCU"})
    with caplog.at_level(logging.WARNING):
        assert [b.key for b in RegistryBrowsers(reg).installed()] == ["Google Chrome"]
    assert any("could not read the browsers under HKCU" in r.getMessage() for r in caplog.records)


def test_browsers_with_no_registry_entries_list_nothing():
    assert RegistryBrowsers(FakeBrowserRegistry({})).installed() == []


def test_browser_launch_passes_the_url_as_its_own_argument():
    calls = []
    browsers = RegistryBrowsers(FakeBrowserRegistry({}), popen=lambda *a, **kw: calls.append((a, kw)))
    url = "https://x.test/a?b=1&c=2"
    browsers.launch(InstalledBrowser("FF", "Firefox", Path(r"C:\x\firefox.exe")), url)
    [(args, kwargs)] = calls
    assert args == ([r"C:\x\firefox.exe", url],)
    assert kwargs["creationflags"] == DETACHED and kwargs["close_fds"] is True and "shell" not in kwargs


@pytest.mark.regression
@pytest.mark.parametrize(
    "url",
    [
        "--new-window",
        "-flag",
        "file:///C:/Windows/win.ini",
        "ms-msdt:/id",
        "javascript:alert(1)",
        "https://",
        "",
        " https://x.test",
    ],
)
def test_browser_launch_refuses_what_is_not_a_web_link(url, caplog):
    """A link starting with "-" was read by the browser as a command-line flag, and any scheme was handed on."""
    calls = []
    browsers = RegistryBrowsers(FakeBrowserRegistry({}), popen=lambda *a, **kw: calls.append(a))
    with (
        caplog.at_level(logging.WARNING, logger="bounty_board.adapters.windows.browsers"),
        pytest.raises(BrowserLaunchError, match="^Firefox: "),
    ):
        browsers.launch(InstalledBrowser("FF", "Firefox", Path(r"C:\x\firefox.exe")), url)
    assert calls == []
    assert [(r.name, r.levelno) for r in caplog.records] == [
        ("bounty_board.adapters.windows.browsers", logging.WARNING)
    ]


def test_browser_launch_failure_names_the_browser():
    def fail(*a, **kw):
        raise FileNotFoundError("no such file")

    browsers = RegistryBrowsers(FakeBrowserRegistry({}), popen=fail)
    with pytest.raises(BrowserLaunchError, match="^Firefox: .*no such file"):
        browsers.launch(InstalledBrowser("FF", "Firefox", Path(r"C:\x\firefox.exe")), "https://x.test")


def test_tray_menu_labels_follow_the_language_once_relabelled(monkeypatch):
    tray = TrayIcon(on_open=lambda: None, on_check=lambda: None, on_quit=lambda: None)
    rebuilt = []
    monkeypatch.setattr(
        tray._icon,
        "update_menu",
        lambda: rebuilt.append([item.text for item in tray._icon.menu if item.text != "- - - -"]),
    )
    choose("es")
    tray.relabel()
    assert rebuilt == [[t("tray.open"), t("tray.check"), t("tray.quit")]]
    assert t("tray.quit") != "Quit"


class _FakeIcon:
    """Stands in for ``pystray.Icon``: ``run`` blocks until ``stop``, like the real message loop."""

    def __init__(self, *args, hang=False) -> None:
        self.title = ""
        self._stopped = threading.Event()
        self._hang = hang

    def run(self) -> None:
        self._stopped.wait(10)

    def stop(self) -> None:
        if not self._hang:
            self._stopped.set()


def _tray(monkeypatch, hang=False) -> TrayIcon:
    from bounty_board.adapters.windows import tray as tray_module

    monkeypatch.setattr(tray_module.pystray, "Icon", lambda *a: _FakeIcon(*a, hang=hang))
    return TrayIcon(on_open=lambda: None, on_check=lambda: None, on_quit=lambda: None)


def test_tray_menu_items_call_their_handlers():
    called = []
    tray = TrayIcon(
        on_open=lambda: called.append("open"),
        on_check=lambda: called.append("check"),
        on_quit=lambda: called.append("quit"),
    )
    items = [item for item in tray._icon.menu if item.text != "- - - -"]
    for item in items:
        item(tray._icon)
    assert called == ["open", "check", "quit"]
    assert items[0].default


def test_tray_starts_on_its_own_thread_and_stops_cleanly(monkeypatch, caplog):
    tray = _tray(monkeypatch)
    with caplog.at_level(logging.INFO, "bounty_board.adapters.windows.tray"):
        tray.start()
        assert tray._thread.is_alive() and tray._thread.name == "bounty-board-tray" and tray._thread.daemon
        tray.stop()
    assert not tray._thread.is_alive()
    assert [r.message for r in caplog.records] == ["tray icon started", "tray icon stopped"]


def test_tray_stopped_before_it_started_is_fine(monkeypatch):
    _tray(monkeypatch).stop()


def test_tray_thread_that_will_not_stop_is_logged(monkeypatch, caplog):
    tray = _tray(monkeypatch, hang=True)
    tray.start()
    monkeypatch.setattr(tray._thread, "join", lambda timeout: None)
    with caplog.at_level(logging.ERROR, "bounty_board.adapters.windows.tray"):
        tray.stop()
    assert "tray thread did not stop" in caplog.text
    tray._icon._stopped.set()


def test_releasing_an_instance_that_never_acquired_is_harmless(tmp_path):
    SingleInstance(tmp_path / "z.lock").release()


def test_off_windows_the_lock_is_a_non_blocking_flock(monkeypatch, tmp_path):
    calls = []
    fake = SimpleNamespace(LOCK_EX=2, LOCK_NB=4, LOCK_UN=8, flock=lambda fd, how: calls.append((fd, how)))
    monkeypatch.setattr(sys, "platform", "linux")
    monkeypatch.setitem(sys.modules, "fcntl", fake)
    spec = importlib.util.spec_from_file_location("single_instance_posix", single_instance.__file__)
    posix = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(posix)
    with open(tmp_path / "p.lock", "a+b") as handle:
        posix._lock(handle)
        posix._unlock(handle)
    assert [how for _, how in calls] == [2 | 4, 8]
