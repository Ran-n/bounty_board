#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:52.631284
Revised: 2026/11/15 00:36:50.786826

The update helper's swap on real folders: the new version copied in and started, and every failure (the app
not quitting, the folder held open, a copy cut halfway) putting the old version back untouched, recording why
and starting it. Plus the helper's own start: the new version's Python, told to run from its own folder.
"""

import ctypes
import json
import os
import shutil
import subprocess
import sys

import pytest

from bounty_board.adapters.windows import update_install as ui
from bounty_board.adapters.windows.packaged import UPDATED_ENV
from bounty_board.application.ports.updates import UpdateError, UpdateProblem


class Popen:
    """Records each start: the command, its working folder and environment."""

    def __init__(self, error: OSError | None = None) -> None:
        self.starts: list[dict] = []
        self.error = error

    def __call__(self, argv, **options):
        if self.error is not None:
            raise self.error
        self.starts.append({"argv": argv, **options})


def tree(folder) -> dict[str, bytes]:
    return {p.relative_to(folder).as_posix(): p.read_bytes() for p in sorted(folder.rglob("*")) if p.is_file()}


@pytest.fixture
def folders(tmp_path):
    target = tmp_path / "apps" / "Bounty Board"
    (target / "data").mkdir(parents=True)
    (target / "bounty-board.exe").write_bytes(b"MZ old")
    (target / "data" / "app.so").write_bytes(b"old code")
    new = tmp_path / "data" / "updates" / "0.17.0" / "app"
    (new / "data").mkdir(parents=True)
    (new / "bounty-board.exe").write_bytes(b"MZ new")
    (new / "data" / "app.so").write_bytes(b"new code")
    (new / "python312.dll").write_bytes(b"dll")
    return target, new, tmp_path / "data" / "updates" / "result.json"


def run(folders, popen, wait=lambda pid, timeout: True, pauses=None, recorded=None):
    target, new, result = folders
    return ui.finish(
        target,
        new,
        "0.16.1",
        4242,
        result,
        wait=wait,
        popen=popen,
        pause=(pauses if pauses is not None else []).append,
        record=lambda folder, version: (recorded if recorded is not None else []).append((folder, version)),
    )


def test_a_swap_records_the_new_version_for_windows_before_starting_it(folders):
    target, _new, _result = folders
    recorded, popen = [], Popen()
    assert run(folders, popen, recorded=recorded) == 0
    assert recorded == [(target, "0.17.0")] and len(popen.starts) == 1


def test_a_failed_swap_records_no_version(folders):
    recorded = []
    assert run(folders, Popen(), wait=lambda pid, timeout: False, recorded=recorded) == 1
    assert recorded == []


def test_the_helper_records_through_the_installers_registry_entry():
    import inspect

    from bounty_board.adapters.windows.installed import record_version

    assert inspect.signature(ui.finish).parameters["record"].default is record_version


def test_a_swap_puts_the_new_files_in_place_keeps_the_old_aside_and_starts_the_new_one(folders):
    target, new, result = folders
    old = tree(target)
    popen = Popen()
    assert run(folders, popen) == 0
    assert tree(target) == tree(new) and tree(ui.previous_folder(target)) == old
    [start] = popen.starts
    assert start["argv"] == [str(target / "bounty-board.exe")] and start["cwd"] == str(target)
    assert start["env"][UPDATED_ENV] == "0.16.1" and start["creationflags"] == ui.DETACHED
    assert not result.exists()


def test_the_new_version_starts_with_none_of_this_pythons_settings(folders, monkeypatch):
    monkeypatch.setenv("PYTHONHOME", "C:/old"), monkeypatch.setenv("PYTHONPATH", "C:/old/app.zip")
    monkeypatch.setenv("FLET_SERVER_PORT", "1234"), monkeypatch.setenv("BOUNTY_BOARD_HOME", "C:/home")
    popen = Popen()
    run(folders, popen)
    env = popen.starts[0]["env"]
    assert "PYTHONHOME" not in env and "PYTHONPATH" not in env and "FLET_SERVER_PORT" not in env
    assert env["BOUNTY_BOARD_HOME"] == "C:/home"


def test_an_app_that_never_quits_leaves_everything_and_starts_the_old_version(folders):
    target, _, result = folders
    old = tree(target)
    popen = Popen()
    assert run(folders, popen, wait=lambda pid, timeout: False) == 1
    assert tree(target) == old and not ui.previous_folder(target).exists()
    recorded = json.loads(result.read_text(encoding="utf-8"))
    assert recorded["ok"] is False and recorded["version"] == "0.17.0" and recorded["problem"] == "busy"
    [start] = popen.starts
    assert start["argv"] == [str(target / "bounty-board.exe")] and UPDATED_ENV not in start["env"]


def test_a_copy_failing_halfway_restores_the_old_folder_byte_for_byte(folders, monkeypatch):
    target, _, result = folders
    old = tree(target)

    def half_copy(src, dst):
        dst.mkdir()
        (dst / "bounty-board.exe").write_bytes(b"MZ ne")
        raise OSError(28, "No space left on device")

    monkeypatch.setattr(ui.shutil, "copytree", half_copy)
    popen = Popen()
    assert run(folders, popen) == 1
    assert tree(target) == old and not ui.previous_folder(target).exists()
    assert json.loads(result.read_text(encoding="utf-8"))["problem"] == "copy"
    assert popen.starts[0]["argv"] == [str(target / "bounty-board.exe")]


def test_a_refused_move_is_tried_again_then_recorded_with_the_folder_untouched(folders, monkeypatch):
    target, _, result = folders
    old = tree(target)

    def refuse(src, dst):
        raise PermissionError(32, "The process cannot access the file because it is being used")

    monkeypatch.setattr(ui.os, "replace", refuse)
    pauses = []
    assert run(folders, Popen(), pauses=pauses) == 1
    assert tree(target) == old and len(pauses) == ui.MOVE_TRIES - 1
    recorded = json.loads(result.read_text(encoding="utf-8"))
    assert recorded["problem"] == "busy" and "being used" in recorded["detail"]


def test_a_move_refused_for_a_moment_still_succeeds(folders, monkeypatch):
    target, new, _ = folders
    real, refusals = os.replace, [1, 1]

    def flaky(src, dst):
        if refusals:
            refusals.pop()
            raise PermissionError(32, "in use")
        real(src, dst)

    monkeypatch.setattr(ui.os, "replace", flaky)
    assert run(folders, Popen()) == 0 and tree(target) == tree(new)


def test_a_previous_folder_left_from_an_earlier_update_is_replaced(folders):
    target, _, _ = folders
    stale = ui.previous_folder(target)
    stale.mkdir()
    (stale / "ancient.dll").write_bytes(b"x")
    assert run(folders, Popen()) == 0
    assert not (stale / "ancient.dll").exists() and (stale / "bounty-board.exe").read_bytes() == b"MZ old"


def test_when_even_the_old_version_cant_start_it_is_logged(folders, caplog):
    assert run(folders, Popen(OSError("no such file")), wait=lambda pid, timeout: False) == 1
    assert "could not start the old version" in caplog.text


def test_when_the_old_folder_cant_be_put_back_the_old_version_starts_from_where_it_is(folders, monkeypatch):
    target, _, _ = folders
    real, calls = os.replace, []

    def once(src, dst):
        calls.append(src)
        if len(calls) > 1:
            raise PermissionError("held")
        real(src, dst)

    monkeypatch.setattr(ui.os, "replace", once)
    monkeypatch.setattr(ui.shutil, "copytree", lambda src, dst: (_ for _ in ()).throw(OSError("copy")))
    popen = Popen()
    assert run(folders, popen) == 1
    assert popen.starts[0]["argv"] == [str(ui.previous_folder(target) / "bounty-board.exe")]


# ------------------------------------------------------------------ the helper's start


def test_the_helper_is_the_new_versions_python_running_from_its_own_folder(tmp_path, monkeypatch):
    monkeypatch.setenv("PYTHONHOME", "C:/apps/old"), monkeypatch.setenv("PYTHONINSPECT", "1")
    monkeypatch.setenv(UPDATED_ENV, "0.15.0")
    prepared, target = tmp_path / "updates" / "0.17.0" / "app", tmp_path / "apps" / "bb"
    popen = Popen()
    ui.start_helper(prepared, target, 4242, "0.16.1", popen)
    [start] = popen.starts
    assert start["argv"] == [
        str(prepared / "pythonw.exe"),
        "-m",
        "bounty_board",
        ui.FINISH_FLAG,
        "--source",
        str(prepared),
        "--target",
        str(target),
        "--wait-pid",
        "4242",
        "--from-version",
        "0.16.1",
    ]
    env = start["env"]
    assert start["cwd"] == str(prepared) and start["creationflags"] == ui.DETACHED
    assert env["PYTHONHOME"] == str(prepared) and "PYTHONINSPECT" not in env and UPDATED_ENV not in env
    assert env["PYTHONPATH"].split(os.pathsep) == [
        str(prepared / "data" / "flutter_assets" / "app" / "app.zip"),
        str(prepared / "site-packages"),
    ]


def test_a_helper_windows_wont_start_is_an_update_error(tmp_path):
    with pytest.raises(UpdateError) as raised:
        ui.start_helper(tmp_path, tmp_path, 1, "0.16.1", Popen(OSError("Access is denied")))
    assert raised.value.problem == UpdateProblem.START


def test_the_installer_starts_the_helper_for_this_process(tmp_path):
    popen = Popen()
    ui.WindowsUpdateInstaller(popen, pid=lambda: 77).start(tmp_path / "new", tmp_path / "app", "0.16.1")
    assert popen.starts[0]["argv"][9] == "77"


def test_from_source_there_is_no_app_folder_to_replace(monkeypatch):
    monkeypatch.setattr(ui, "host_executable", lambda: None)
    installer = ui.WindowsUpdateInstaller()
    assert installer.app_folder() is None and installer.leftover() is None


def test_packaged_the_app_folder_is_the_executables_and_a_leftover_is_found(tmp_path, monkeypatch):
    app = tmp_path / "Bounty Board"
    app.mkdir()
    monkeypatch.setattr(ui, "host_executable", lambda: app / "bounty-board.exe")
    installer = ui.WindowsUpdateInstaller()
    assert installer.app_folder() == app and installer.leftover() is None
    ui.previous_folder(app).mkdir()
    assert installer.leftover() == tmp_path / "Bounty Board.previous"


def test_can_write_a_writable_folder_and_leaves_nothing(tmp_path):
    assert ui.WindowsUpdateInstaller().can_write(tmp_path) and list(tmp_path.iterdir()) == []


def test_can_write_is_false_where_windows_refuses(tmp_path, caplog):
    read_only = tmp_path / "locked"
    read_only.mkdir()
    subprocess.run(
        ["icacls", str(read_only), "/deny", f"{os.environ['USERNAME']}:(W)"], check=True, capture_output=True
    )
    try:
        assert not ui.can_write(read_only)
    finally:
        subprocess.run(["icacls", str(read_only), "/remove:d", os.environ["USERNAME"]], check=True, capture_output=True)
    assert "can't be written" in caplog.text


def test_can_write_is_false_for_a_folder_that_isnt_there(tmp_path):
    assert not ui.can_write(tmp_path / "gone")


# ------------------------------------------------------------------ waiting for the app to quit


def test_a_process_that_ends_is_seen_to_end():
    child = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(0.3)"])
    assert ui.wait_for_exit(child.pid, 10)
    child.wait()


def test_a_process_still_running_is_waited_for_only_as_long_as_asked():
    child = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(30)"])
    try:
        assert not ui.wait_for_exit(child.pid, 0.2)
    finally:
        child.kill()
        child.wait()


def test_a_process_already_gone_counts_as_ended():
    child = subprocess.Popen([sys.executable, "-c", "pass"])
    child.wait()
    assert ui.wait_for_exit(child.pid, 1)


def test_the_old_folder_keeps_working_after_a_real_copy(folders):
    """``copytree`` itself, not a stand-in: the new files land byte for byte."""
    target, new, _ = folders
    assert run(folders, Popen()) == 0
    assert (target / "python312.dll").read_bytes() == b"dll"
    shutil.rmtree(ui.previous_folder(target))


def test_the_system_process_is_never_counted_as_gone():
    """PID 4 is the System process: refused to a plain account, watched (and still running) by an administrator."""
    assert not ui.wait_for_exit(4, 0.1)


class RefusingKernel:
    """A kernel32 whose OpenProcess is refused with "access denied", as Windows answers for a protected process."""

    ACCESS_DENIED = 5

    def __init__(self, *args, **kwargs) -> None:
        def refuse(access: int, inherit: bool, pid: int) -> int:
            ctypes.set_last_error(self.ACCESS_DENIED)
            return 0

        def never(*args) -> int:
            raise AssertionError("no handle was opened, so nothing to wait for or close")

        def never_closed(*args) -> int:
            raise AssertionError("no handle was opened, so nothing to close")

        # plain functions, as the code sets argtypes and restype on them like on the real ones
        self.OpenProcess, self.WaitForSingleObject, self.CloseHandle = refuse, never, never_closed


@pytest.mark.regression
def test_a_process_windows_wont_let_us_watch_is_not_counted_as_gone(caplog):
    """Being refused says nothing about the process having ended. The test asked the real System process, which an
    administrator (GitHub's runner) is allowed to open, so there it failed."""
    assert not ui.wait_for_exit(4, 0.1, load=RefusingKernel)
    assert "could not watch process 4 (error 5)" in caplog.text


def test_a_failure_that_cant_be_recorded_is_logged(folders, monkeypatch, caplog):
    target, _, result = folders
    result.parent.mkdir(parents=True, exist_ok=True)
    monkeypatch.setattr(type(result), "write_text", lambda *a, **k: (_ for _ in ()).throw(OSError("disk full")))
    assert run(folders, Popen(), wait=lambda pid, timeout: False) == 1
    assert "could not record the failed update" in caplog.text


def test_a_process_id_that_was_never_used_counts_as_ended():
    assert ui.wait_for_exit(0x7FFFFFF0, 0.1)
