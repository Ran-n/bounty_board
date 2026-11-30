#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:51.881868
Revised: 2026/11/23 08:01:43.222505

Whether a new version of the app is out: asked of the release feed at start and every 24 hours on the
scheduler's thread (while the Check for new versions switch is on), and whenever the user presses Check now.
The release interval has nothing to do with how often events change, so it is not the site check's interval.
The last check's time is kept in memory only: every start checks once anyway.

What is offered follows the skipped version live: Skip this version hides the offer at once, without a new
check, and it stays hidden until a newer release comes out.

In the packaged app a release with its Windows zip and checksum can also be installed (``UpdateInstall``):
Install checks that the app folder can be written, downloads the zip into ``<data>/updates/<version>/``,
checks and unpacks it on a thread of its own; then Restart to update starts the helper that swaps the app
folder and quits the app the clean way. The restart is the user's to pick: one in the middle of a
registration would lose it. A version prepared but not yet installed is found again at the next start.
"""

import datetime as dt
import json
import logging
import shutil
import threading
from collections.abc import Callable
from dataclasses import dataclass, replace
from enum import StrEnum
from pathlib import Path

from bounty_board.application.clock import Clock
from bounty_board.application.ports.settings import SettingsRepository
from bounty_board.application.ports.updates import (
    ReleaseFeed,
    ReleaseFeedError,
    UpdateDownloader,
    UpdateError,
    UpdateInstaller,
    UpdateProblem,
)
from bounty_board.domain.updates import Release, ReleaseState, Version, release_state, version_or_none

logger = logging.getLogger("bounty_board.application.updates")

UPDATE_CHECK_EVERY = dt.timedelta(hours=24)


@dataclass(frozen=True, slots=True)
class UpdateStatus:
    offered: Release | None
    """The release to tell the user about: newer than the running one and than the skipped one."""
    latest: Release | None
    """The latest release the feed named; kept when a later check fails."""
    checked_at: dt.datetime | None
    """When the feed was last asked (whatever it answered); ``None`` before the first time."""
    error: ReleaseFeedError | None
    """Why the last check failed (the UI words it with ``failures.failure_text``); ``None`` when it worked."""
    newer: bool = False
    """The latest release is newer than the running one (offered, or skipped)."""
    checking: bool = False
    """A check is running now."""
    no_build: Release | None = None
    """The latest release is newer, but has no signed build to install (zip, ``.b3`` or signature missing)."""

    @property
    def skipped(self) -> bool:
        """The latest release is newer than the running one, but the user skipped it."""
        return self.newer and self.offered is None and self.no_build is None


class UpdateChecker:
    def __init__(self, feed: ReleaseFeed, settings: SettingsRepository, current_version: str, clock: Clock) -> None:
        """``current_version`` is the running app's (``unknown`` when it can't be told: then any release is
        offered)."""
        self._feed = feed
        self._settings = settings
        self.current_version = current_version
        self._current: Version | None = version_or_none(current_version)
        self._clock = clock
        self._lock = threading.Lock()
        """One check at a time: the scheduler's and a Check now can overlap."""
        self._latest: Release | None = None
        self._checked_at: dt.datetime | None = None
        self._error: ReleaseFeedError | None = None
        self._checking = False
        self._announced: set[Version] = set()

    @property
    def status(self) -> UpdateStatus:
        latest = self._latest
        state = release_state(self._current, latest, self._settings.current.updates.skipped) if latest else None
        offered = latest if state is ReleaseState.AVAILABLE else None
        no_build = latest if state is ReleaseState.NO_BUILD else None
        newer = latest is not None and self._is_newer(latest)
        return UpdateStatus(offered, latest, self._checked_at, self._error, newer, self._checking, no_build)

    def _is_newer(self, release: Release) -> bool:
        return self._current is None or release.version > self._current

    def due(self, now: dt.datetime) -> bool:
        """Whether the automatic check should run: the switch is on and the last one is 24 hours old (or none)."""
        if not self._settings.current.updates.check:
            return False
        return self._checked_at is None or now - self._checked_at >= UPDATE_CHECK_EVERY

    def check(self) -> UpdateStatus:
        """Ask the feed now; a failure is logged and kept in ``status.error``, never raised."""
        with self._lock:
            self._checking = True
            try:
                latest = self._feed.latest()
            except ReleaseFeedError as ex:
                logger.warning("checking for a new version failed: %s", ex)
                self._error = ex
            else:
                self._latest, self._error = latest, None
                self._announce(latest)
            finally:
                self._checked_at = self._clock()
                self._checking = False
        return self.status

    def _announce(self, latest: Release) -> None:
        if not self._is_newer(latest):
            logger.debug("latest release %s; running %s: up to date", latest.version, self.current_version)
        elif latest.version not in self._announced:
            self._announced.add(latest.version)
            logger.info("version %s is out (running %s)", latest.version, self.current_version)
            if not latest.installable:
                logger.info("release %s has no signed build yet: not offered", latest.version)


DOWNLOAD_THREAD = "bounty-board-update-download"
CLEANUP_THREAD = "bounty-board-update-cleanup"
RESULT_FILE = "result.json"
PREPARED = "app"
EXECUTABLE = "bounty-board.exe"
MB = 1024 * 1024


class InstallPhase(StrEnum):
    IDLE = "idle"
    CHECKING_FOLDER = "checking-folder"
    DOWNLOADING = "downloading"
    READY = "ready"
    FAILED = "failed"


@dataclass(frozen=True, slots=True)
class InstallState:
    phase: InstallPhase = InstallPhase.IDLE
    version: str = ""
    """The version being prepared, ready, or that failed."""
    done: int = 0
    total: int | None = None
    """Bytes downloaded, and the download's size when the server said it."""
    folder: Path | None = None
    """Ready: the unpacked new version. Failed with ``NOT_WRITABLE``: the app folder that can't be written."""
    problem: UpdateProblem | None = None

    @property
    def busy(self) -> bool:
        return self.phase in (InstallPhase.CHECKING_FOLDER, InstallPhase.DOWNLOADING)

    @property
    def percent(self) -> int | None:
        return min(100, self.done * 100 // self.total) if self.total else None

    @property
    def megabytes(self) -> int:
        return self.done // MB


@dataclass(frozen=True, slots=True)
class FailedUpdate:
    """An install the helper couldn't finish (``updates/result.json``): the old version was put back."""

    version: str
    problem: UpdateProblem
    detail: str


class UpdateInstall:
    def __init__(
        self, downloader: UpdateDownloader, installer: UpdateInstaller, updates_dir: Path, current_version: str
    ) -> None:
        self._downloader = downloader
        self._installer = installer
        self._dir = updates_dir
        self._current_version = current_version
        self._current = version_or_none(current_version)
        self._stop = threading.Event()
        self._lock = threading.Lock()
        self._thread: threading.Thread | None = None
        self._listeners: list[Callable[[], None]] = []
        self._state = self._pending() or InstallState()

    @property
    def state(self) -> InstallState:
        return self._state

    @property
    def supported(self) -> bool:
        """Installing works only in the packaged app: from source there is no app folder to replace."""
        return self._installer.app_folder() is not None

    def offers(self, release: Release | None) -> bool:
        """Whether ``release`` can be installed from inside the app (packaged, with the zip and its checksum)."""
        return release is not None and release.installable and self.supported

    def subscribe(self, listener: Callable[[], None]) -> None:
        """``listener`` is called (from the download thread) whenever the state changes."""
        self._listeners.append(listener)

    def install(self, release: Release) -> bool:
        """Prepare ``release`` on a thread of its own; ``False`` when one is already being prepared."""
        with self._lock:
            if self._state.busy:
                logger.info("install of %s asked while one is running: ignored", release.version)
                return False
            self._set(InstallState(InstallPhase.CHECKING_FOLDER, str(release.version)))
            self._thread = threading.Thread(
                target=self._prepare_safely, args=(release,), name=DOWNLOAD_THREAD, daemon=True
            )
            self._thread.start()
        return True

    def _prepare_safely(self, release: Release) -> None:
        """``prepare`` on the download thread: a bug ends it as a failure the user can retry, never stuck busy."""
        try:
            self.prepare(release)
        except Exception as ex:
            logger.exception("preparing version %s stopped on an unexpected error", release.version)
            self._fail(str(release.version), UpdateError(UpdateProblem.UNEXPECTED, f"{type(ex).__name__}: {ex}"))

    def prepare(self, release: Release) -> InstallState:
        """Check the app folder can be written, then download, check and unpack ``release`` (on the calling
        thread; ``install`` runs it on one of its own)."""
        version = str(release.version)
        self._set(InstallState(InstallPhase.CHECKING_FOLDER, version))
        app = self._installer.app_folder()
        if app is None or not self._installer.can_write(app):
            return self._fail(version, UpdateError(UpdateProblem.NOT_WRITABLE, f"can't write {app}"), app)
        self._set(InstallState(InstallPhase.DOWNLOADING, version))
        try:
            folder = self._downloader.download(release, self._dir / version, self._progress(), self._stop)
        except UpdateError as ex:
            return self._fail(version, ex)
        return self._set(InstallState(InstallPhase.READY, version, folder=folder))

    def restart(self, quit_app: Callable[[], bool]) -> bool:
        """Start the helper for the prepared version, then quit the app the clean way (the helper waits for it);
        ``False`` when nothing is ready or the helper couldn't be started (the state says why)."""
        state, app = self._state, self._installer.app_folder()
        if state.phase != InstallPhase.READY or state.folder is None or app is None:
            logger.warning("restart to update asked with nothing ready (%s)", state.phase)
            return False
        try:
            self._installer.start(state.folder, app, self._current_version)
        except UpdateError as ex:
            self._fail(state.version, ex)
            return False
        logger.info("restarting to update to %s", state.version)
        if not quit_app():
            logger.error("the app could not be quit for the update: the helper will put this version back")
        return True

    def last_result(self) -> FailedUpdate | None:
        """The failed install the helper recorded, read once (the file is deleted); ``None`` when there is none."""
        path = self._dir / RESULT_FILE
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except FileNotFoundError:
            return None
        except (OSError, ValueError) as ex:
            logger.warning("could not read %s: %s", path, ex)
            data = {}
        try:
            path.unlink(missing_ok=True)
        except OSError as ex:
            logger.warning("could not delete %s: %s", path, ex)
        if not isinstance(data, dict):
            data = {}
        try:
            problem = UpdateProblem(data.get("problem"))
        except ValueError:
            problem = UpdateProblem.COPY
        failed = FailedUpdate(str(data.get("version", "")), problem, str(data.get("detail", "")))
        logger.warning("the last update, to %s, failed: %s", failed.version or "?", failed.detail or problem)
        return failed

    def clean_up(self) -> None:
        """Delete, on a thread of its own, what earlier updates left: the old version's folder they moved aside, and
        prepared versions no newer than this one. A failure is logged and tried again at the next start."""
        threading.Thread(target=self.clean_up_now, name=CLEANUP_THREAD, daemon=True).start()

    def clean_up_now(self) -> None:
        stale = [self._installer.leftover()]
        try:
            if self._dir.is_dir():
                stale += [d for d in self._dir.iterdir() if d.is_dir() and self._is_spent(d.name)]
        except OSError as ex:
            logger.warning("could not list %s: %s", self._dir, ex)
        for folder in stale:
            if folder is None:
                continue
            try:
                shutil.rmtree(folder)
            except OSError as ex:
                logger.warning("could not delete %s (tried again at the next start): %s", folder, ex)
            else:
                logger.info("deleted %s, left by an earlier update", folder)

    def stop(self) -> None:
        """The app is shutting down: a download stops (and deletes its partial file)."""
        self._stop.set()
        thread = self._thread
        if thread is not None and thread.is_alive():
            thread.join(10)
            if thread.is_alive():
                logger.error("the update download did not stop within 10 s")

    def _is_spent(self, name: str) -> bool:
        """Whether a folder is a prepared version no newer than this one; anything not named as a version was
        not put there by an update and is left alone."""
        return version_or_none(name) is not None and not self._is_newer(name)

    def _is_newer(self, name: str) -> bool:
        version = version_or_none(name)
        return version is not None and (self._current is None or version > self._current)

    def _pending(self) -> InstallState | None:
        """A newer version already unpacked by an earlier run: ready to install without downloading again."""
        try:
            if not self.supported or not self._dir.is_dir():
                return None
            ready = [
                (version_or_none(d.name), d / PREPARED)
                for d in self._dir.iterdir()
                if self._is_newer(d.name) and (d / PREPARED / EXECUTABLE).is_file()
            ]
        except OSError as ex:
            logger.warning("could not look for a prepared update in %s: %s", self._dir, ex)
            return None
        if not ready:
            return None
        version, folder = max(ready)
        logger.info("version %s was prepared by an earlier run: ready to install", version)
        return InstallState(InstallPhase.READY, str(version), folder=folder)

    def _progress(self) -> Callable[[int, int | None], None]:
        def report(done: int, total: int | None) -> None:
            before = self._state
            now = replace(before, done=done, total=total)
            self._state = now
            moved = now.percent != before.percent if total else now.megabytes != before.megabytes
            if moved or done == 0:
                self._notify()

        return report

    def _fail(self, version: str, error: UpdateError, folder: Path | None = None) -> InstallState:
        level = logging.INFO if error.problem == UpdateProblem.CANCELLED else logging.WARNING
        logger.log(level, "preparing version %s failed: %s", version, error)
        return self._set(InstallState(InstallPhase.FAILED, version, folder=folder, problem=error.problem))

    def _set(self, state: InstallState) -> InstallState:
        if (state.phase, state.version) != (self._state.phase, self._state.version):
            logger.info("update %s: %s", state.version, state.phase)
        self._state = state
        self._notify()
        return state

    def _notify(self) -> None:
        for listener in list(self._listeners):
            try:
                listener()
            except Exception:
                logger.exception("update listener failed")
