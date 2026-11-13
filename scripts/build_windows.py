#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/11 16:59:13.356753
Revised: 2026/11/13 19:12:00.910043

Build the Windows release: ``flet build windows``, the build group taken back
out of ``.venv``, then ``dist/bounty-board-<version>-windows.zip`` (the build
folder plus the interpreter the app's second windows and start at logon need
beside the executable) and ``dist/bounty-board-<version>-windows-setup.exe``
(the installer: the same files, compiled by Inno Setup from
``installer/bounty-board.iss``), each with its BLAKE3 checksum (``.b3``, the
``b3sum`` format). The zip is also what the app downloads to update itself.

That interpreter goes into the zip and the installer only, never into ``build/windows``: a run from
source uses the last ``.exe`` it finds there as its Flet window, and a
``pythonw.exe`` there made every source run, the desktop tests included, end
at once.

The built executable reads any argument as a Flet server's address, so the app
starts its sign-in and page windows with the ``pythonw.exe`` shipped beside it
(``bounty_board.adapters.windows.packaged``). It must be the same Python series
as the bundled ``python3XX.dll``; this script runs on the project's pinned
Python (``.python-version``), which ``tests/test_bundled_python.py`` holds to it.

The installer needs Inno Setup 6 (``winget install JRSoftware.InnoSetup``); the
build stops before the Flet build when it isn't there.

Run: ``uv run python scripts/build_windows.py``; with ``--installer-only`` it
skips the Flet build and packs the ``build/windows`` already there.
"""

import argparse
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

from bounty_board.adapters.windows.icon import write_ico

logger = logging.getLogger("build_windows")

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build" / "windows"
DIST = ROOT / "dist"
LAUNCHER = "pythonw.exe"
INSTALLER_SCRIPT = Path("installer", "bounty-board.iss")
ISCC = "ISCC.exe"
INNO_FOLDER = "Inno Setup 6"
INNO_HOMES = ("LOCALAPPDATA", "ProgramFiles(x86)", "ProgramFiles")
"""Environment variables naming where Inno Setup installs: ``Programs`` under the first (for one user), straight
under the others."""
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


def inno_compiler(env: dict[str, str] | None = None, which: Callable[[str], str | None] = shutil.which) -> Path:
    """Inno Setup's command-line compiler: on the ``PATH``, else where its own installer puts it."""
    env = dict(os.environ) if env is None else env
    if found := which(ISCC):
        return Path(found)
    for name in INNO_HOMES:
        if home := env.get(name):
            folder = Path(home, "Programs") if name == "LOCALAPPDATA" else Path(home)
            if (candidate := folder / INNO_FOLDER / ISCC).is_file():
                return candidate
    raise BuildError(f"{ISCC} not found: install Inno Setup 6 (winget install JRSoftware.InnoSetup)")


def checksum_of(artifact: Path) -> Path:
    """Write ``artifact``'s BLAKE3 beside it, in the ``b3sum`` format."""
    checksum = artifact.with_name(artifact.name + ".b3")
    hasher = blake3.blake3()
    with artifact.open("rb") as data:
        for chunk in iter(lambda: data.read(1 << 20), b""):
            hasher.update(chunk)
    checksum.write_text(f"{hasher.hexdigest()}  {artifact.name}\n", encoding="utf-8", newline="\n")
    return checksum


def installer_command(
    compiler: Path, script: Path, build: Path, dist: Path, version: str, launcher: Path, icon: Path
) -> list[str]:
    """Compile ``script`` quietly (errors still print) with this build's values."""
    return [
        str(compiler),
        "/Q",
        f"/DAppVersion={version}",
        f"/DBuildDir={build}",
        f"/DLauncher={launcher}",
        f"/DIconFile={icon}",
        f"/O{dist}",
        str(script),
    ]


def installer(
    run: Callable[..., object], compiler: Path, root: Path, version: str, launcher: Path
) -> tuple[Path, Path]:
    """Compile the installer from ``build/windows`` and ``launcher`` into ``dist``, and write its ``.b3``."""
    dist = root / "dist"
    dist.mkdir(parents=True, exist_ok=True)
    work = root / "build" / "installer"
    work.mkdir(parents=True, exist_ok=True)
    icon = write_ico(work / "bounty-board.ico")
    setup = dist / f"bounty-board-{version}-windows-setup.exe"
    setup.unlink(missing_ok=True)  # a failed compile must not leave the last one there to be shipped
    script, out = root / INSTALLER_SCRIPT, root / "build" / "windows"
    run(installer_command(compiler, script, out, dist, version, launcher, icon), cwd=root, check=True)
    if not setup.is_file():
        raise BuildError(f"Inno Setup did not write {setup}")
    return setup, checksum_of(setup)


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
    return archive, checksum_of(archive)


def build(
    run: Callable[..., object] = subprocess.run,
    root: Path = ROOT,
    *,
    flet: bool = True,
    find_compiler: Callable[[], Path] = inno_compiler,
) -> list[Path]:
    """The zip, the installer and their checksums: ``[zip, zip.b3, setup, setup.b3]``. ``flet=False`` packs the
    build already in ``build/windows``."""
    version = project_version(root)
    compiler = find_compiler()  # before the Flet build, which takes minutes: a missing compiler stops at once
    logger.info("building Bounty Board %s for Windows", version)
    out = root / "build" / "windows"
    if flet:
        run(FLET_BUILD, cwd=root, env={**os.environ, **UTF8}, check=True)
        try:
            launcher = launcher_for(out, Path(sys.base_prefix), sys.version_info[:2])
        finally:
            run(SYNC, cwd=root, check=True)  # the build group made httpx load click, rich and pygments at every start
    else:
        launcher = launcher_for(out, Path(sys.base_prefix), sys.version_info[:2])
    logger.info("shipping %s from %s", LAUNCHER, launcher.parent)
    archive, checksum = pack(out, root / "dist", version, {LAUNCHER: launcher})
    logger.info("compiling the installer with %s", compiler)
    setup, setup_checksum = installer(run, compiler, root, version, launcher)
    return [archive, checksum, setup, setup_checksum]


def main(argv: list[str] | None = None) -> int:
    logging.basicConfig(level=logging.INFO, format="%(message)s")
    parser = argparse.ArgumentParser(description="Build the Windows zip and installer.")
    parser.add_argument("--installer-only", action="store_true", help="skip the Flet build: pack build/windows as is")
    args = parser.parse_args(sys.argv[1:] if argv is None else argv)
    try:
        built = build(flet=not args.installer_only)
    except (BuildError, subprocess.CalledProcessError) as ex:
        logger.error("build failed: %s", ex)
        return 1
    for artifact in built:
        logger.info("built %s (%d bytes)", artifact.name, artifact.stat().st_size)
    return 0


if __name__ == "__main__":
    sys.exit(main())
