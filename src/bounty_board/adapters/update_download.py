#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:51.593085
Revised: 2026/11/15 00:17:39.326798

Download a release's Windows zip, check it, unpack it: in that order, each step only once the one before it
worked, with nothing partial left behind when one fails.

1. The ``.b3`` file (``b3sum`` format: ``<64 hex digits>  <name>``) is read first, so a release without a
   readable checksum is refused before anything big is downloaded.
2. The ``.sig`` file must be a signature of that checksum's digest by a trusted release key
   (``adapters.release_signing``). A release without one, an unreadable one, or one that doesn't verify is
   refused (``UpdateProblem.UNSIGNED``) before the zip is requested at all.
3. The zip streams to ``bounty-board-<version>-windows.zip`` in 64 KiB chunks, hashed on the way; quitting
   the app stops it (the stop event) and the partial file is deleted.
4. Its BLAKE3 hash must match; a mismatch deletes it.
5. It unpacks into ``app.partial`` and becomes ``app`` only when every entry stayed inside it (no ``..``, no
   absolute names: zip slip) and ``bounty-board.exe`` is at its top. The zip is deleted afterwards.
"""

import logging
import shutil
import threading
import zipfile
import zlib
from collections.abc import Mapping
from pathlib import Path, PurePosixPath, PureWindowsPath
from typing import NoReturn

import blake3
import httpx

from bounty_board.adapters import http_retry
from bounty_board.adapters.github_releases import zip_name
from bounty_board.adapters.http_errors import one_line, safe_url
from bounty_board.adapters.release_signing import ReleaseVerifier, SignatureError
from bounty_board.adapters.windows.packaged import EXECUTABLE
from bounty_board.application.ports.updates import Progress, UpdateError, UpdateProblem
from bounty_board.domain.updates import Release

logger = logging.getLogger("bounty_board.adapters.update_download")

CHUNK = 64 * 1024
MAX_ZIP_BYTES = 1024 * 1024 * 1024
"""No release comes near this: a download that goes past it is stopped before it fills the disk."""
MAX_SMALL_BYTES = 4096
"""A ``.b3`` or ``.sig`` is a line of text: an answer longer than this is not one, and is read no further."""
APP_FOLDER = "app"
TIMEOUT = httpx.Timeout(30.0, read=60.0)
HEX = frozenset("0123456789abcdef")
UNREADABLE_ZIP = (zipfile.BadZipFile, zlib.error, EOFError, NotImplementedError, RuntimeError)
"""What ``zipfile`` raises for an archive it can't read: not a zip, a broken or cut-short entry, a compression
method or an encryption it doesn't support."""


class ZipDownloader:
    def __init__(self, client: httpx.Client, trusted_keys: Mapping[str, str]) -> None:
        """``trusted_keys``: the public release keys by key id (the app passes ``TRUSTED_RELEASE_KEYS``)."""
        self._client = client
        self._verifier = ReleaseVerifier(trusted_keys)

    def download(self, release: Release, target_dir: Path, progress: Progress, stop: threading.Event) -> Path:
        if release.zip_url is None or release.checksum_url is None:
            raise UpdateError(UpdateProblem.UNREACHABLE, f"release {release.version} has no Windows zip or checksum")
        version = str(release.version)
        expected = self._expected_hash(release.checksum_url)
        self._check_signature(release, expected)
        try:
            target_dir.mkdir(parents=True, exist_ok=True)
        except OSError as ex:
            raise UpdateError(UpdateProblem.DISK, f"creating {target_dir}: {ex}") from ex
        archive = target_dir / zip_name(version)
        try:
            actual = self._fetch(release.zip_url, archive, progress, stop)
            if actual != expected:
                logger.warning("%s doesn't match its checksum: expected %s, got %s", archive.name, expected, actual)
                raise UpdateError(UpdateProblem.DAMAGED, f"checksum mismatch for {archive.name}")
            logger.info("%s downloaded and checked (%d bytes)", archive.name, archive.stat().st_size)
            return _unpack(archive, target_dir / APP_FOLDER)
        finally:
            _remove(archive)

    def _check_signature(self, release: Release, digest: str) -> None:
        """Refuse ``release`` unless its ``.sig`` signs ``digest`` with a trusted key; the zip is not requested."""
        if release.signature_url is None:
            self._refuse(release, "it has no .sig file")
        data = self._read_small(release.signature_url)
        try:
            self._verifier.check(digest, data)
        except SignatureError as ex:
            self._refuse(release, str(ex))

    def _refuse(self, release: Release, why: str) -> NoReturn:
        logger.warning("refusing version %s: it isn't signed by Bounty Board (%s)", release.version, why)
        raise UpdateError(UpdateProblem.UNSIGNED, f"version {release.version}: {why}")

    def _expected_hash(self, url: str) -> str:
        data = self._read_small(url)
        words = data.decode("utf-8", errors="replace").split()
        digest = words[0].lower() if words else ""
        if len(data) > MAX_SMALL_BYTES or len(digest) != 64 or not set(digest) <= HEX:
            raise UpdateError(UpdateProblem.DAMAGED, f"{safe_url(url)} holds no BLAKE3 hash")
        return digest

    def _read_small(self, url: str) -> bytes:
        """A small file's bytes (a checksum or a signature), read only to ``MAX_SMALL_BYTES`` and a chunk past it."""
        try:
            response = http_retry.send(self._client, "GET", url, stream=True, follow_redirects=True, timeout=TIMEOUT)
            try:
                response.raise_for_status()
                data = b""
                for chunk in response.iter_bytes(MAX_SMALL_BYTES + 1):
                    data += chunk
                    if len(data) > MAX_SMALL_BYTES:
                        break
                return data
            finally:
                response.close()
        except httpx.HTTPError as ex:
            raise UpdateError(UpdateProblem.UNREACHABLE, f"{safe_url(url)}: {one_line(ex)}") from ex

    def _fetch(self, url: str, archive: Path, progress: Progress, stop: threading.Event) -> str:
        """Stream ``url`` into ``archive``; its BLAKE3 hash."""
        hasher, done = blake3.blake3(), 0
        try:
            response = http_retry.send(self._client, "GET", url, stream=True, follow_redirects=True, timeout=TIMEOUT)
            try:
                response.raise_for_status()
                total = _length(response)
                progress(0, total)
                with archive.open("wb") as out:
                    for chunk in response.iter_bytes(CHUNK):
                        if stop.is_set():
                            raise UpdateError(UpdateProblem.CANCELLED, f"{archive.name}: stopped at {done} bytes")
                        done += len(chunk)
                        if done > MAX_ZIP_BYTES:
                            raise UpdateError(UpdateProblem.DAMAGED, f"{archive.name}: over {MAX_ZIP_BYTES} bytes")
                        out.write(chunk)
                        hasher.update(chunk)
                        progress(done, total)
            finally:
                response.close()
        except httpx.HTTPError as ex:
            raise UpdateError(UpdateProblem.UNREACHABLE, f"{safe_url(url)}: {one_line(ex)}") from ex
        except OSError as ex:
            raise UpdateError(UpdateProblem.DISK, f"writing {archive}: {ex}") from ex
        if total is not None and done != total:
            raise UpdateError(UpdateProblem.UNREACHABLE, f"{archive.name}: cut short at {done} of {total} bytes")
        return hasher.hexdigest()


def _length(response: httpx.Response) -> int | None:
    """The body's size as sent, when it is also what ``iter_bytes`` gives (no compression on the way)."""
    if response.headers.get("Content-Encoding", "identity") != "identity":
        return None
    try:
        total = int(response.headers["Content-Length"])
    except (KeyError, ValueError):
        return None
    return total if total >= 0 else None


def _unpack(archive: Path, folder: Path) -> Path:
    """Unpack ``archive`` into ``folder`` (replacing one left from before); every entry must stay inside it."""
    partial = folder.with_name(folder.name + ".partial")
    try:
        for leftover in (partial, folder):
            if leftover.exists():
                shutil.rmtree(leftover)
        partial.mkdir()
        root = partial.resolve()
        with zipfile.ZipFile(archive) as bundle:
            for entry in bundle.infolist():
                _check_entry(entry.filename, root)
            for entry in bundle.infolist():
                bundle.extract(entry, partial)
        if not (partial / EXECUTABLE).is_file():
            raise UpdateError(UpdateProblem.NO_EXE, f"{archive.name} has no {EXECUTABLE} at its top")
        partial.rename(folder)
    except UpdateError:
        _remove_tree(partial)
        raise
    except (OSError, *UNREADABLE_ZIP) as ex:
        _remove_tree(partial)
        problem = UpdateProblem.DAMAGED if isinstance(ex, UNREADABLE_ZIP) else UpdateProblem.DISK
        raise UpdateError(problem, f"unpacking {archive.name}: {ex}") from ex
    logger.info("unpacked into %s", folder)
    return folder


def _check_entry(name: str, root: Path) -> None:
    """Refuse an absolute name, a drive, or one whose resolved path leaves ``root`` (zip slip)."""
    windows, posix = PureWindowsPath(name), PurePosixPath(name)
    if windows.drive or windows.root or posix.is_absolute():
        raise UpdateError(UpdateProblem.UNSAFE, f"absolute entry {name!r}")
    if not (root / name).resolve().is_relative_to(root):
        raise UpdateError(UpdateProblem.UNSAFE, f"entry {name!r} leaves the folder")


def _remove(path: Path) -> None:
    try:
        path.unlink(missing_ok=True)
    except OSError as ex:
        logger.warning("could not delete %s: %s", path, ex)


def _remove_tree(path: Path) -> None:
    if not path.exists():
        return
    try:
        shutil.rmtree(path)
    except OSError as ex:
        logger.warning("could not delete %s: %s", path, ex)
