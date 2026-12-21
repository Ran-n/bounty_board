#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 19:11:45.071041
Revised: 2026/12/21 16:33:49.055245

``installer/bounty-board-0.x.iss`` (the 0.x script; ``bounty-board.iss`` is the Rust app's, tested by
``crates/tools/release/tests/installer.rs``): its names are the app's own, it speaks every language the app does, and,
compiled for real under test-only names (so no real install is touched), it installs for the current user
with the uninstaller beside the app folder, refuses while the app runs, survives an update from inside the
app, and uninstalls everything it and the app put there except the user's data.
"""

import contextlib
import importlib.util
import os
import re
import subprocess
import time
import winreg
from pathlib import Path

import pytest

from bounty_board import i18n
from bounty_board.adapters.windows import autostart, installed, packaged
from bounty_board.adapters.windows import update_install as ui
from bounty_board.adapters.windows.installed import RunningMark, record_version

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "installer" / "bounty-board-0.x.iss"
spec = importlib.util.spec_from_file_location("build_windows_for_installer", ROOT / "scripts" / "build_windows.py")
build_windows = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build_windows)

TEST_NAME = "Bounty Board Installer Test"
TEST_ID = "{0B0A7DB0-7E57-4E57-8E57-0B0A7DB0A7D0}"
TEST_MUTEX = "BountyBoard.Test.Installer"
TEST_RUN_VALUE = "BountyBoardInstallerTest"
TEST_KEY = rf"Software\Microsoft\Windows\CurrentVersion\Uninstall\{TEST_ID}_is1"
SILENT = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]
TIMEOUT_S = 120


def defines() -> dict[str, str]:
    text = SCRIPT.read_text(encoding="utf-8")
    return dict(re.findall(r'^\s*#define (\w+) "(.*)"\s*$', text, re.MULTILINE))


def test_the_scripts_names_are_the_apps():
    names = defines()
    assert names["AppId"] == "{" + installed.APP_ID, "a literal { is doubled in Inno Setup"
    assert names["AppMutex"] == installed.RUNNING_MUTEX
    assert names["AppSubfolder"] == installed.APP_SUBFOLDER
    assert names["AppExe"] == packaged.EXECUTABLE
    assert (names["RunKey"], names["RunValue"]) == (autostart.RUN_KEY, autostart.VALUE_NAME)


def test_the_installer_speaks_every_language_the_app_does():
    text = SCRIPT.read_text(encoding="utf-8")
    languages = set(re.findall(r'^Name: "(\w+)"; MessagesFile:', text, re.MULTILINE))
    assert languages == {path.stem for path in (Path(i18n.__file__).parent / "locales").glob("*.json")}
    for own in re.findall(r'MessagesFile: "(?!compiler:)([^"]+)"', text):
        assert (SCRIPT.parent / own).is_file(), f"{own} is not shipped beside the script"


def test_it_installs_for_the_current_user_so_the_app_can_update_itself():
    text = SCRIPT.read_text(encoding="utf-8")
    assert "PrivilegesRequired=lowest" in text
    assert "OutputBaseFilename=bounty-board-{#AppVersion}-windows-setup" in text


def compiler() -> Path:
    try:
        return build_windows.inno_compiler()
    except build_windows.BuildError as ex:
        pytest.skip(str(ex))


@pytest.fixture(scope="module")
def setup_exe(tmp_path_factory) -> Path:
    """The real script compiled around a tiny stand-in build, under names no real install uses."""
    iscc = compiler()
    work = tmp_path_factory.mktemp("installer")
    build = work / "build"
    (build / "data").mkdir(parents=True)
    (build / "bounty-board.exe").write_bytes(b"MZ 9.8.7")
    (build / "python312.dll").write_bytes(b"dll")
    (build / "data" / "app.so").write_bytes(b"code 9.8.7")
    launcher = work / "pythonw.exe"
    launcher.write_bytes(b"pythonw")
    icon = build_windows.write_ico(work / "icon.ico")
    command = build_windows.installer_command(iscc, SCRIPT, build, work / "dist", "9.8.7", launcher, icon)
    extra = [
        f"/DAppName={TEST_NAME}",
        f"/DAppId={{{TEST_ID}",
        f"/DAppMutex={TEST_MUTEX}",
        f"/DRunValue={TEST_RUN_VALUE}",
    ]
    done = subprocess.run([*command[:-1], *extra, command[-1]], capture_output=True, text=True, timeout=TIMEOUT_S)
    assert done.returncode == 0, done.stdout + done.stderr
    setup = work / "dist" / "bounty-board-9.8.7-windows-setup.exe"
    assert setup.is_file()
    return setup


def uninstall_values() -> dict[str, str] | None:
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, TEST_KEY) as key:
            return {
                name: winreg.QueryValueEx(key, name)[0] for name in ("InstallLocation", "DisplayVersion", "DisplayName")
            }
    except FileNotFoundError:
        return None


def run_value() -> str | None:
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, autostart.RUN_KEY) as key:
            return winreg.QueryValueEx(key, TEST_RUN_VALUE)[0]
    except FileNotFoundError:
        return None


def set_run_value(command: str | None) -> None:
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, autostart.RUN_KEY, 0, winreg.KEY_SET_VALUE) as key:
        if command is not None:
            winreg.SetValueEx(key, TEST_RUN_VALUE, 0, winreg.REG_SZ, command)
            return
        with contextlib.suppress(FileNotFoundError):  # not set: nothing to clear
            winreg.DeleteValue(key, TEST_RUN_VALUE)


def shortcut() -> Path:
    return Path(os.environ["APPDATA"], "Microsoft", "Windows", "Start Menu", "Programs", f"{TEST_NAME}.lnk")


def install(setup: Path, folder: Path) -> int:
    return subprocess.run([str(setup), *SILENT, f"/DIR={folder}"], timeout=TIMEOUT_S).returncode


def uninstall(folder: Path) -> None:
    """Run the uninstaller and wait for the folder to go: it finishes from a copy of itself in the temp folder."""
    uninstaller = folder / "unins000.exe"
    if uninstaller.is_file():
        code = subprocess.run([str(uninstaller), *SILENT], timeout=TIMEOUT_S).returncode
        deadline = time.monotonic() + 30
        while folder.exists() and time.monotonic() < deadline:
            time.sleep(0.2)
        assert code == 0 and not folder.exists(), f"the uninstaller left {folder} behind (exit code {code})"


@pytest.fixture
def installed_app(setup_exe, tmp_path):
    folder = tmp_path / "Bounty Board"
    try:
        assert install(setup_exe, folder) == 0
        yield folder
    finally:
        uninstall(folder)
        set_run_value(None)


def tree(folder: Path) -> dict[str, bytes]:
    return {p.relative_to(folder).as_posix(): p.read_bytes() for p in sorted(folder.rglob("*")) if p.is_file()}


def test_an_install_puts_the_app_below_its_uninstaller_and_registers_it(installed_app):
    app = installed_app / "app"
    assert tree(app) == {
        "bounty-board.exe": b"MZ 9.8.7",
        "data/app.so": b"code 9.8.7",
        "python312.dll": b"dll",
        "pythonw.exe": b"pythonw",
    }
    assert (installed_app / "unins000.exe").is_file() and not (app / "unins000.exe").exists()
    values = uninstall_values()
    assert values == {"InstallLocation": f"{installed_app}\\", "DisplayVersion": "9.8.7", "DisplayName": TEST_NAME}
    assert shortcut().is_file()


def test_setup_refuses_while_the_app_is_running(setup_exe, tmp_path):
    folder = tmp_path / "Bounty Board"
    mark = RunningMark(TEST_MUTEX)
    assert mark.hold()
    try:
        assert install(setup_exe, folder) != 0
    finally:
        mark.release()
        uninstall(folder)
    assert not (folder / "app").exists() and uninstall_values() is None


def test_an_update_from_inside_the_app_keeps_the_uninstaller_and_shows_the_new_version(installed_app, tmp_path):
    app = installed_app / "app"
    new = tmp_path / "data" / "updates" / "9.9.0" / "app"
    new.mkdir(parents=True)
    (new / "bounty-board.exe").write_bytes(b"MZ 9.9.0")
    (new / "added.dll").write_bytes(b"new in 9.9.0")
    starts = []
    code = ui.finish(
        app,
        new,
        "9.8.7",
        4242,
        tmp_path / "result.json",
        wait=lambda pid, timeout: True,
        popen=lambda argv, **options: starts.append(argv),
        record=lambda folder, version: record_version(folder, version, key=TEST_KEY),
    )
    assert code == 0 and starts == [[str(app / "bounty-board.exe")]]
    assert tree(app) == {"bounty-board.exe": b"MZ 9.9.0", "added.dll": b"new in 9.9.0"}
    assert (installed_app / "unins000.exe").is_file() and (installed_app / "unins000.dat").is_file()
    assert uninstall_values()["DisplayVersion"] == "9.9.0"
    assert ui.previous_folder(app).parent == installed_app, "the old version is kept aside inside the install folder"


def test_installing_again_replaces_an_updated_app_with_a_clean_folder(setup_exe, installed_app):
    app = installed_app / "app"
    (app / "left-by-a-newer-version.dll").write_bytes(b"stale")
    previous = ui.previous_folder(app)
    previous.mkdir()
    (previous / "bounty-board.exe").write_bytes(b"MZ older")
    assert install(setup_exe, installed_app) == 0
    assert sorted(tree(app)) == ["bounty-board.exe", "data/app.so", "python312.dll", "pythonw.exe"]
    assert not previous.exists()


def test_uninstalling_removes_the_updated_app_its_entry_and_its_start_at_logon(installed_app, tmp_path):
    app = installed_app / "app"
    (app / "added-by-an-update.dll").write_bytes(b"not in the installer's list")
    previous = ui.previous_folder(app)
    previous.mkdir()
    (previous / "bounty-board.exe").write_bytes(b"MZ older")
    data = tmp_path / "data"
    data.mkdir()
    (data / "bounty_board.db").write_bytes(b"the user's events")
    set_run_value(f'"{app}\\pythonw.exe" -c "start"')
    uninstall(installed_app)
    assert not installed_app.exists()
    assert uninstall_values() is None and run_value() is None and not shortcut().exists()
    assert (data / "bounty_board.db").read_bytes() == b"the user's events"


def test_uninstalling_keeps_the_start_at_logon_of_a_copy_elsewhere(installed_app, tmp_path):
    elsewhere = f'"{tmp_path}\\unzipped\\pythonw.exe" -c "start"'
    set_run_value(elsewhere)
    uninstall(installed_app)
    assert not installed_app.exists() and run_value() == elsewhere
