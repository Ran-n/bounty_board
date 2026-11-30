#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:51.803674
Revised: 2026/11/15 00:17:45.808438

Where the app learns about its own new versions, and how it downloads one and swaps it in.
"""

import threading
from collections.abc import Callable
from enum import StrEnum
from pathlib import Path
from typing import Protocol

from bounty_board.application.ports.site import SiteLayoutError, SourceError
from bounty_board.domain.updates import Release


class ReleaseFeedError(SourceError):
    """The release feed couldn't be read (offline, a timeout, an HTTP error, the rate limit); the text is for the
    log, the user reads ``failures.failure_text``."""


class ReleaseFeedLayoutError(ReleaseFeedError, SiteLayoutError):
    """The feed answered with something the app doesn't understand (no tag, a tag that isn't a version, bad JSON)."""


class ReleaseFeed(Protocol):
    def latest(self) -> Release:
        """The latest published release (no drafts, no pre-releases); ``ReleaseFeedError`` when it can't be read."""
        ...


class UpdateProblem(StrEnum):
    """What went wrong preparing or installing an update; the UI words each (``settings.updates.problem.*``)."""

    UNREACHABLE = "unreachable"
    """The download (or its checksum) couldn't be read: offline, a timeout, an HTTP error, cut short."""
    DAMAGED = "damaged"
    """The zip doesn't match its BLAKE3 checksum (or the checksum file is unreadable)."""
    UNSIGNED = "unsigned"
    """The release has no signature, or its signature isn't Bounty Board's (unreadable, or not made with a key the
    app trusts): refused before the zip is downloaded."""
    UNSAFE = "unsafe"
    """The zip has an entry that would land outside the folder it unpacks into, or an absolute one."""
    NO_EXE = "no_exe"
    """The zip has no ``bounty-board.exe`` at its top."""
    DISK = "disk"
    """Windows refused to write the download or unpack it (no space, no permission)."""
    NOT_WRITABLE = "not_writable"
    """The app's own folder can't be written (unzipped under Program Files), so it can't be replaced."""
    BUSY = "busy"
    """The app folder couldn't be moved aside: the app didn't quit in time, or a window is open inside it."""
    COPY = "copy"
    """The new version's files couldn't be copied into place (the old version was put back)."""
    START = "start"
    """The update helper couldn't be started."""
    CANCELLED = "cancelled"
    """The app is shutting down: the download stopped."""
    UNEXPECTED = "unexpected"
    """A bug stopped the preparation (its traceback is in the log)."""


class UpdateError(Exception):
    """Preparing or installing an update failed; ``problem`` is what the user reads, the text is for the log."""

    def __init__(self, problem: UpdateProblem, detail: str) -> None:
        super().__init__(f"{problem}: {detail}")
        self.problem = problem
        self.detail = detail


type Progress = Callable[[int, int | None], None]
"""Called with the bytes downloaded so far and the total (``None`` when the server doesn't say)."""


class UpdateDownloader(Protocol):
    def download(self, release: Release, target_dir: Path, progress: Progress, stop: threading.Event) -> Path:
        """Download ``release``'s zip into ``target_dir``, check it against its checksum and unpack it; the
        unpacked app folder. ``UpdateError`` on any failure, with nothing partial left behind."""
        ...


class UpdateInstaller(Protocol):
    def app_folder(self) -> Path | None:
        """The folder of the packaged app that is running; ``None`` when run from source (nothing to replace)."""
        ...

    def can_write(self, folder: Path) -> bool:
        """Whether files can be created in ``folder``."""
        ...

    def leftover(self) -> Path | None:
        """The old version's folder an earlier update moved aside and didn't get to delete, if there is one."""
        ...

    def start(self, prepared: Path, target: Path, old_version: str) -> None:
        """Start the helper that waits for this process to quit, then replaces ``target`` with ``prepared`` and
        starts the new version; ``UpdateError`` (``START``) when it can't be started."""
        ...
