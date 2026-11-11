#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/11 16:59:13.261363
Revised: 2026/11/11 17:09:36.478956

``scripts/build_windows.py``: the shipped interpreter matches the bundled
Python, the zip holds the build folder with forward-slash names and a b3sum
checksum, and the build group always leaves ``.venv`` again.
"""

import importlib.metadata
import importlib.util
import subprocess
import sys
import zipfile
from pathlib import Path

import blake3
import pytest

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "build_windows.py"
spec = importlib.util.spec_from_file_location("build_windows", SCRIPT)
build_windows = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build_windows)


def fake_build(folder: Path, dll: str = "python312.dll") -> Path:
    (folder / "data").mkdir(parents=True)
    (folder / "bounty-board.exe").write_bytes(b"exe")
    (folder / dll).write_bytes(b"dll")
    (folder / "data" / "app.so").write_bytes(b"so")
    return folder


def fake_home(folder: Path) -> Path:
    folder.mkdir()
    (folder / "pythonw.exe").write_bytes(b"pythonw")
    return folder


def test_the_version_is_pyprojects():
    assert build_windows.project_version() == importlib.metadata.version("bounty-board")


def test_the_bundled_python_is_read_from_its_dll(tmp_path):
    assert build_windows.bundled_python(fake_build(tmp_path)) == (3, 12)
    assert build_windows.bundled_python(fake_build(tmp_path / "next", "python313.dll")) == (3, 13)


def test_a_build_without_python_is_refused(tmp_path):
    (tmp_path / "python3.dll").write_bytes(b"stable ABI only")
    with pytest.raises(build_windows.BuildError, match="no python3XX.dll"):
        build_windows.bundled_python(tmp_path)


@pytest.mark.regression
def test_the_launcher_second_windows_need_is_shipped(tmp_path):
    """The 0.16.0 build had no interpreter beside the executable, so no sign-in window could open."""
    out = fake_build(tmp_path / "build")
    launcher = build_windows.add_launcher(out, fake_home(tmp_path / "py"), (3, 12))
    assert launcher == out / "pythonw.exe" and launcher.read_bytes() == b"pythonw"


def test_a_launcher_of_another_series_is_refused(tmp_path):
    out = fake_build(tmp_path / "build")
    with pytest.raises(build_windows.BuildError, match=r"this Python is 3.14 but the build bundles 3.12"):
        build_windows.add_launcher(out, fake_home(tmp_path / "py"), (3, 14))
    assert not (out / "pythonw.exe").exists()


def test_a_python_without_a_launcher_is_refused(tmp_path):
    out = fake_build(tmp_path / "build")
    (tmp_path / "py").mkdir()
    with pytest.raises(build_windows.BuildError, match="pythonw.exe not found"):
        build_windows.add_launcher(out, tmp_path / "py", (3, 12))


def test_the_zip_holds_the_build_with_a_b3sum_checksum(tmp_path):
    out = fake_build(tmp_path / "build")
    archive, checksum = build_windows.pack(out, tmp_path / "dist", "9.8.7")
    assert archive.name == "bounty-board-9.8.7-windows.zip"
    with zipfile.ZipFile(archive) as bundle:
        assert sorted(bundle.namelist()) == ["bounty-board.exe", "data/app.so", "python312.dll"]
        assert bundle.read("data/app.so") == b"so"
    assert checksum.read_bytes() == f"{blake3.blake3(archive.read_bytes()).hexdigest()}  {archive.name}\n".encode()


def test_a_build_runs_flet_adds_the_launcher_syncs_and_packs(tmp_path, monkeypatch):
    (tmp_path / "pyproject.toml").write_text('[project]\nversion = "1.2.3"\n', encoding="utf-8")
    monkeypatch.setattr(sys, "base_prefix", str(fake_home(tmp_path / "py")))
    monkeypatch.setattr(sys, "version_info", (3, 12, 13, "final", 0))
    runs = []

    def run(args, cwd, check, env=None):
        runs.append((args, env and env.get("PYTHONIOENCODING")))
        if args == build_windows.FLET_BUILD:
            fake_build(tmp_path / "build" / "windows")

    archive, checksum = build_windows.build(run, tmp_path)
    assert runs == [(build_windows.FLET_BUILD, "utf-8"), (build_windows.SYNC, None)]
    assert archive == tmp_path / "dist" / "bounty-board-1.2.3-windows.zip" and checksum.exists()
    assert "pythonw.exe" in zipfile.ZipFile(archive).namelist()


def test_the_build_group_leaves_the_venv_even_when_the_launcher_is_refused(tmp_path, monkeypatch):
    (tmp_path / "pyproject.toml").write_text('[project]\nversion = "1.2.3"\n', encoding="utf-8")
    monkeypatch.setattr(sys, "version_info", (3, 14, 0, "final", 0))
    runs = []

    def run(args, cwd, check, env=None):
        runs.append(args)
        if args == build_windows.FLET_BUILD:
            fake_build(tmp_path / "build" / "windows")

    with pytest.raises(build_windows.BuildError):
        build_windows.build(run, tmp_path)
    assert runs == [build_windows.FLET_BUILD, build_windows.SYNC]


def test_main_reports_a_failed_step(monkeypatch, caplog):
    def failing(*_args, **_kwargs):
        raise subprocess.CalledProcessError(1, build_windows.FLET_BUILD)

    monkeypatch.setattr(build_windows, "build", lambda: failing())
    with caplog.at_level("ERROR", logger="build_windows"):
        assert build_windows.main() == 1
    assert "build failed" in caplog.text


def test_main_names_what_it_built(tmp_path, monkeypatch, caplog):
    archive = tmp_path / "bounty-board-1.2.3-windows.zip"
    archive.write_bytes(b"zip")
    monkeypatch.setattr(build_windows, "build", lambda: (archive, tmp_path / "x.b3"))
    with caplog.at_level("INFO", logger="build_windows"):
        assert build_windows.main() == 0
    assert "built bounty-board-1.2.3-windows.zip (3 bytes)" in caplog.text
