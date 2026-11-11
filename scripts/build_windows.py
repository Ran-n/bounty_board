#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/11 16:59:13.356753
Revised: 2026/11/11 17:39:31.630561

Build the Windows release: ``flet build windows``, the build group taken back
out of ``.venv``, then ``dist/bounty-board-<version>-windows.zip`` (the build
folder plus the interpreter the app's second windows and start at logon need
beside the executable) with its BLAKE3 checksum (``.b3``, the ``b3sum`` format).

That interpreter goes into the zip only, never into ``build/windows``: a run from
source uses the last ``.exe`` it finds there as its Flet window, and a
``pythonw.exe`` there made every source run, the desktop tests included, end
at once.

The built executable reads any argument as a Flet server's address, so the app
starts its sign-in and page windows with the ``pythonw.exe`` shipped beside it
(``bounty_board.adapters.windows.packaged``). It must be the same Python series
as the bundled ``python3XX.dll``; this script runs on the project's pinned
Python (``.python-version``), which ``tests/test_bundled_python.py`` holds to it.

Run: ``uv run python scripts/build_windows.py``
"""

import logging
import os
import re
import subprocess
import sys
import tomllib
import zipfile
from collections.abc import Callable
from pathlib import Path

import blake3

logger = logging.getLogger("build_windows")

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build" / "windows"
DIST = ROOT / "dist"
LAUNCHER = "pythonw.exe"
FLET_BUILD = ["uv", "run", "--group", "build", "flet", "build", "windows", "--yes"]
SYNC = ["uv", "sync"]
UTF8 = {"PYTHONIOENCODING": "utf-8", "PYTHONUTF8": "1"}
"""Without these, rich's progress spinner fails on the cp1252 console and stops the build half-way."""


class BuildError(RuntimeError):
    """A step of the build went wrong; the message says which."""


def project_version(root: Path = ROOT) -> str:
    return tomllib.loads((root / "pyproject.toml").read_text(encoding="utf-8"))["project"]["version"]


def bundled_python(build: Path) -> tuple[int, int]:
    """The Python series the build bundles, from its ``python3XX.dll``."""
    for dll in sorted(build.glob("python3*.dll")):
        if match := re.fullmatch(r"python3(\d+)\.dll", dll.name, re.IGNORECASE):
            return 3, int(match.group(1))
    raise BuildError(f"no python3XX.dll in {build}: the Flet build did not finish")


def launcher_for(build: Path, home: Path, series: tuple[int, int]) -> Path:
    """The ``pythonw.exe`` of the Python at ``home`` (of ``series``), checked to match the bundled one."""
    bundled = bundled_python(build)
    if series != bundled:
        raise BuildError(
            f"this Python is {series[0]}.{series[1]} but the build bundles {bundled[0]}.{bundled[1]}: "
            "run the build on the bundled version"
        )
    source = home / LAUNCHER
    if not source.is_file():
        raise BuildError(f"{source} not found")
    return source


def pack(build: Path, dist: Path, version: str, extra: dict[str, Path] | None = None) -> tuple[Path, Path]:
    """Zip the build folder's contents and ``extra`` (name in the zip → file), with forward-slash names, and
    write its ``.b3`` beside it."""
    dist.mkdir(parents=True, exist_ok=True)
    archive = dist / f"bounty-board-{version}-windows.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as bundle:
        for path in sorted(build.rglob("*")):
            if path.is_file():
                bundle.write(path, path.relative_to(build).as_posix())
        for name, path in (extra or {}).items():
            bundle.write(path, name)
    checksum = archive.with_name(archive.name + ".b3")
    hasher = blake3.blake3()
    with archive.open("rb") as data:
        for chunk in iter(lambda: data.read(1 << 20), b""):
            hasher.update(chunk)
    checksum.write_text(f"{hasher.hexdigest()}  {archive.name}\n", encoding="utf-8", newline="\n")
    return archive, checksum


def build(run: Callable[..., object] = subprocess.run, root: Path = ROOT) -> tuple[Path, Path]:
    version = project_version(root)
    logger.info("building Bounty Board %s for Windows", version)
    run(FLET_BUILD, cwd=root, env={**os.environ, **UTF8}, check=True)
    try:
        launcher = launcher_for(root / "build" / "windows", Path(sys.base_prefix), sys.version_info[:2])
    finally:
        run(SYNC, cwd=root, check=True)  # the build group made httpx load click, rich and pygments at every start
    logger.info("shipping %s from %s", LAUNCHER, launcher.parent)
    return pack(root / "build" / "windows", root / "dist", version, {LAUNCHER: launcher})


def main() -> int:
    logging.basicConfig(level=logging.INFO, format="%(message)s")
    try:
        archive, checksum = build()
    except (BuildError, subprocess.CalledProcessError) as ex:
        logger.error("build failed: %s", ex)
        return 1
    logger.info("built %s (%d bytes) and %s", archive.name, archive.stat().st_size, checksum.name)
    return 0


if __name__ == "__main__":
    sys.exit(main())
