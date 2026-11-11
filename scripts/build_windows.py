#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/11 16:59:13.356753
Revised: 2026/11/11 17:09:33.646200

Build the Windows release: ``flet build windows``, the interpreter the app's
second windows and start-at-logon need beside the executable, the build group
taken back out of ``.venv``, then ``dist/bounty-board-<version>-windows.zip``
with its BLAKE3 checksum (``.b3``, the ``b3sum`` format).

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
import shutil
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


def add_launcher(build: Path, home: Path, series: tuple[int, int]) -> Path:
    """Copy ``pythonw.exe`` from the Python at ``home`` (of ``series``) beside the built executable."""
    bundled = bundled_python(build)
    if series != bundled:
        raise BuildError(
            f"this Python is {series[0]}.{series[1]} but the build bundles {bundled[0]}.{bundled[1]}: "
            "run the build on the bundled version"
        )
    source = home / LAUNCHER
    if not source.is_file():
        raise BuildError(f"{source} not found")
    return Path(shutil.copy2(source, build / LAUNCHER))


def pack(build: Path, dist: Path, version: str) -> tuple[Path, Path]:
    """Zip the build folder's contents (forward-slash names) and write its ``.b3`` beside it."""
    dist.mkdir(parents=True, exist_ok=True)
    archive = dist / f"bounty-board-{version}-windows.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as bundle:
        for path in sorted(build.rglob("*")):
            if path.is_file():
                bundle.write(path, path.relative_to(build).as_posix())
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
        launcher = add_launcher(root / "build" / "windows", Path(sys.base_prefix), sys.version_info[:2])
        logger.info("added %s", launcher.name)
    finally:
        run(SYNC, cwd=root, check=True)  # the build group made httpx load click, rich and pygments at every start
    return pack(root / "build" / "windows", root / "dist", version)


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
