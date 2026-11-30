#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:52.716601
Revised: 2026/11/23 08:01:44.167242

``UpdateChecker``: when the automatic check is due, what it offers (following Skip live), and its failures kept
in the status, logged, never raised. ``UpdateInstall``: the install's states, the helper started before the
app quits, a prepared version found again at the next start, the helper's record of a failure, and the
clean-up of what earlier updates left.
"""

import datetime as dt
import json
import logging
import threading

import pytest

from bounty_board.application.ports.updates import ReleaseFeedError, UpdateError, UpdateProblem
from bounty_board.application.updates import (
    CLEANUP_THREAD,
    DOWNLOAD_THREAD,
    MB,
    RESULT_FILE,
    UPDATE_CHECK_EVERY,
    FailedUpdate,
    InstallPhase,
    UpdateChecker,
    UpdateInstall,
)
from bounty_board.domain.updates import Version
from tests.fakes import START, FakeReleaseFeed, FakeUpdateDownloader, FakeUpdateInstaller, release

LOGGER = "bounty_board.application.updates"


@pytest.fixture
def feed():
    return FakeReleaseFeed(release("0.17.0"))


@pytest.fixture
def checker(feed, settings, clock):
    return UpdateChecker(feed, settings, "0.16.1", clock)


def test_due_at_start_not_right_after_a_check_and_again_after_24_hours(checker, clock):
    assert checker.due(clock())
    checker.check()
    assert not checker.due(clock())
    clock.advance(hours=23, minutes=59)
    assert not checker.due(clock())
    clock.advance(minutes=1)
    assert checker.due(clock()) and dt.timedelta(hours=24) == UPDATE_CHECK_EVERY


def test_with_the_switch_off_nothing_is_due(checker, settings, clock):
    settings.update(lambda s: setattr(s.updates, "check", False))
    assert not checker.due(clock())


def test_a_newer_release_is_offered(checker):
    status = checker.check()
    assert status.offered is status.latest and status.offered.version == Version(0, 17, 0)
    assert status.newer and not status.skipped and status.error is None and status.checked_at == START


def test_an_unsigned_newer_release_is_announced_as_no_build_and_never_offered(feed, checker, caplog):
    caplog.set_level(logging.INFO, logger="bounty_board.application.updates")
    feed.result = release("0.17.0", signed=False)
    status = checker.check()
    assert status.offered is None and status.no_build is not None and str(status.no_build.version) == "0.17.0"
    assert status.newer and not status.skipped
    assert "release 0.17.0 has no signed build yet" in caplog.text
    feed.result = release("0.17.0")
    status = checker.check()
    assert status.offered is not None and status.no_build is None


@pytest.mark.parametrize("latest", ["0.16.1", "0.16.0"], ids=["same", "older"])
def test_the_same_or_an_older_release_offers_nothing(feed, checker, latest):
    feed.result = release(latest)
    status = checker.check()
    assert status.offered is None and not status.newer and not status.skipped


def test_skipping_after_a_check_hides_the_offer_without_a_new_check(feed, checker, settings):
    checker.check()
    settings.update(lambda s: setattr(s.updates, "skipped", "0.17.0"))
    status = checker.status
    assert status.offered is None and status.skipped and feed.calls == 1
    settings.update(lambda s: setattr(s.updates, "skipped", ""))
    assert checker.status.offered is not None


def test_a_release_newer_than_the_skipped_one_is_offered_again(feed, checker, settings):
    settings.update(lambda s: setattr(s.updates, "skipped", "0.17.0"))
    feed.result = release("0.18.0")
    assert checker.check().offered.version == Version(0, 18, 0)


def test_with_the_running_version_unknown_any_release_is_offered(feed, settings, clock):
    checker = UpdateChecker(feed, settings, "unknown", clock)
    assert checker.check().offered is not None and checker.current_version == "unknown"


def test_a_feed_error_is_kept_and_logged_and_the_last_release_stays(feed, checker, clock, caplog):
    checker.check()
    feed.result = ReleaseFeedError("https://api.test: HTTP 403 Forbidden")
    clock.advance(hours=24)
    with caplog.at_level(logging.WARNING, LOGGER):
        status = checker.check()
    assert status.error is feed.result and status.latest.version == Version(0, 17, 0)
    assert status.offered is not None and status.checked_at == clock()
    assert [(r.name, r.levelno) for r in caplog.records] == [(LOGGER, logging.WARNING)]
    assert "HTTP 403 Forbidden" in caplog.text


def test_a_failed_check_waits_a_day_too_so_the_rate_limit_isnt_hammered(feed, checker, clock):
    feed.result = ReleaseFeedError("offline")
    checker.check()
    clock.advance(hours=1)
    assert not checker.due(clock())


def test_a_check_that_works_again_clears_the_error(feed, checker):
    feed.result = ReleaseFeedError("offline")
    checker.check()
    feed.result = release("0.17.0")
    assert checker.check().error is None


def test_before_any_check_nothing_is_known(checker):
    status = checker.status
    assert (status.offered, status.latest, status.checked_at, status.error, status.checking) == (
        None,
        None,
        None,
        None,
        False,
    )


def test_a_new_version_is_logged_once_however_often_it_is_seen(feed, checker, caplog):
    with caplog.at_level(logging.INFO, LOGGER):
        checker.check()
        checker.check()
        feed.result = release("0.18.0")
        checker.check()
    lines = [r.getMessage() for r in caplog.records if r.levelno == logging.INFO]
    assert lines == ["version 0.17.0 is out (running 0.16.1)", "version 0.18.0 is out (running 0.16.1)"]


def test_being_up_to_date_logs_nothing_at_info(feed, checker, caplog):
    feed.result = release("0.16.1")
    with caplog.at_level(logging.INFO, LOGGER):
        checker.check()
    assert not [r for r in caplog.records if r.levelno >= logging.INFO]


def test_checking_shows_while_the_feed_is_asked_and_checks_run_one_at_a_time(settings, clock):
    asked, release_it = threading.Event(), threading.Event()
    calls = []

    class SlowFeed:
        def latest(self):
            calls.append(threading.current_thread().name)
            asked.set()
            release_it.wait(5)
            return release("0.17.0")

    checker = UpdateChecker(SlowFeed(), settings, "0.16.1", clock)
    first = threading.Thread(target=checker.check, name="first")
    second = threading.Thread(target=checker.check, name="second")
    first.start()
    assert asked.wait(5) and checker.status.checking
    second.start()
    second.join(0.2)
    assert calls == ["first"]  # the second waits for the first to end
    release_it.set()
    first.join(5)
    second.join(5)
    assert calls == ["first", "second"] and not checker.status.checking


# ------------------------------------------------------------------ installing (UpdateInstall)


@pytest.fixture
def app_folder(tmp_path):
    folder = tmp_path / "apps" / "Bounty Board"
    folder.mkdir(parents=True)
    return folder


@pytest.fixture
def installer(app_folder):
    return FakeUpdateInstaller(app_folder)


@pytest.fixture
def downloader():
    return FakeUpdateDownloader()


@pytest.fixture
def updates_dir(tmp_path):
    return tmp_path / "data" / "updates"


@pytest.fixture
def installs(downloader, installer, updates_dir):
    return UpdateInstall(downloader, installer, updates_dir, "0.16.1")


def test_preparing_goes_from_the_folder_check_through_the_download_to_ready(installs, updates_dir, caplog):
    phases = []
    installs.subscribe(lambda: phases.append((installs.state.phase, installs.state.percent)))
    with caplog.at_level(logging.INFO, LOGGER):
        state = installs.prepare(release("0.17.0"))
    assert state.phase == InstallPhase.READY and state.folder == updates_dir / "0.17.0" / "app"
    assert phases[0][0] == InstallPhase.CHECKING_FOLDER and phases[-1][0] == InstallPhase.READY
    assert [pct for p, pct in phases if p == InstallPhase.DOWNLOADING] == [None, 0, 25, 50, 100]
    assert "update 0.17.0: ready" in caplog.text and "update 0.17.0: downloading" in caplog.text


def test_progress_without_a_size_counts_megabytes(installs, downloader):
    downloader.total, downloader.steps = None, (0, 512 * 1024, 3 * MB, 3 * MB + 10)
    told = []
    installs.subscribe(lambda: told.append(installs.state.megabytes))
    installs.prepare(release("0.17.0"))
    assert told.count(3) == 1  # once per megabyte, not per chunk


def test_an_app_folder_that_cant_be_written_fails_before_downloading(installs, installer, downloader, app_folder):
    installer.writable = False
    state = installs.prepare(release("0.17.0"))
    assert state.phase == InstallPhase.FAILED and state.problem == UpdateProblem.NOT_WRITABLE
    assert state.folder == app_folder and downloader.calls == []


def test_a_download_failure_is_kept_in_the_state_and_logged(installs, downloader, caplog):
    downloader.error = UpdateError(UpdateProblem.DAMAGED, "checksum mismatch")
    with caplog.at_level(logging.WARNING, LOGGER):
        state = installs.prepare(release("0.17.0"))
    assert state.phase == InstallPhase.FAILED and state.problem == UpdateProblem.DAMAGED
    assert "checksum mismatch" in caplog.text


def test_a_release_refused_as_unsigned_fails_the_install_before_anything_is_ready(installs, downloader, caplog):
    downloader.error = UpdateError(UpdateProblem.UNSIGNED, "version 0.17.0: it has no .sig file")
    with caplog.at_level(logging.WARNING, LOGGER):
        state = installs.prepare(release("0.17.0", signed=False))
    assert state.phase == InstallPhase.FAILED and state.problem == UpdateProblem.UNSIGNED
    assert state.folder is None and installs.state is state
    assert "it has no .sig file" in caplog.text
    assert installs.restart(lambda: True) is False


def test_install_prepares_on_a_thread_of_its_own_and_only_once_at_a_time(installs, downloader):
    downloader.hold = threading.Event()
    assert installs.install(release("0.17.0"))
    assert installs.state.busy and not installs.install(release("0.17.0"))
    assert installs._thread.name == DOWNLOAD_THREAD
    downloader.hold.set()
    installs._thread.join(5)
    assert installs.state.phase == InstallPhase.READY and len(downloader.calls) == 1


@pytest.mark.regression
def test_a_bug_on_the_download_thread_fails_the_install_instead_of_leaving_it_busy(installs, downloader, caplog):
    """An exception other than ``UpdateError`` used to end the thread with the state still downloading, so
    Install stayed greyed out ("Downloading…") until the app was restarted."""
    downloader.error = KeyError("boom")
    with caplog.at_level(logging.ERROR, LOGGER):
        assert installs.install(release("0.17.0"))
        installs._thread.join(5)
    state = installs.state
    assert state.phase == InstallPhase.FAILED and state.problem == UpdateProblem.UNEXPECTED and not state.busy
    assert "unexpected error" in caplog.text and "KeyError" in caplog.text
    downloader.error = None
    assert installs.install(release("0.17.0"))  # it can be tried again at once
    installs._thread.join(5)
    assert installs.state.phase == InstallPhase.READY


def test_stopping_ends_a_running_download(installs, downloader):
    downloader.hold = threading.Event()
    installs.install(release("0.17.0"))
    downloader.hold.set()
    installs.stop()
    assert not installs._thread.is_alive()


def test_restart_starts_the_helper_before_quitting(installs, installer, app_folder):
    installs.prepare(release("0.17.0"))
    assert installs.restart(lambda: installer.order.append("quit") or True)
    assert installer.order == ["helper", "quit"]
    assert installer.started == [(installs.state.folder, app_folder, "0.16.1")]


def test_restart_with_nothing_ready_does_nothing(installs, installer):
    quits = []
    assert not installs.restart(lambda: quits.append(1) or True)
    assert installer.started == [] and quits == []


def test_a_helper_that_wont_start_keeps_the_app_running_and_says_why(installs, installer):
    installs.prepare(release("0.17.0"))
    installer.error = UpdateError(UpdateProblem.START, "Access is denied")
    quits = []
    assert not installs.restart(lambda: quits.append(1) or True)
    assert quits == [] and installs.state.problem == UpdateProblem.START


def test_an_app_that_wont_quit_is_logged(installs, caplog):
    installs.prepare(release("0.17.0"))
    with caplog.at_level(logging.ERROR, LOGGER):
        assert installs.restart(lambda: False)
    assert "could not be quit" in caplog.text


def test_install_is_offered_only_packaged_and_with_both_files(installs, installer):
    assert installs.offers(release("0.17.0")) and installs.supported
    assert not installs.offers(release("0.17.0", installable=False)) and not installs.offers(None)
    installer.app = None
    assert not installs.offers(release("0.17.0")) and not installs.supported


def test_a_version_prepared_by_an_earlier_run_is_ready_at_the_next_start(downloader, installer, updates_dir):
    for version in ("0.17.0", "0.18.0", "0.16.0"):
        (updates_dir / version / "app").mkdir(parents=True)
        (updates_dir / version / "app" / "bounty-board.exe").write_bytes(b"MZ")
    (updates_dir / "0.19.0" / "app").mkdir(parents=True)  # unpacked without the executable: not ready
    state = UpdateInstall(downloader, installer, updates_dir, "0.16.1").state
    assert state.phase == InstallPhase.READY and state.version == "0.18.0"
    assert state.folder == updates_dir / "0.18.0" / "app"


def test_from_source_a_prepared_folder_is_ignored(downloader, updates_dir):
    (updates_dir / "0.17.0" / "app").mkdir(parents=True)
    (updates_dir / "0.17.0" / "app" / "bounty-board.exe").write_bytes(b"MZ")
    installs = UpdateInstall(downloader, FakeUpdateInstaller(None), updates_dir, "0.16.1")
    assert installs.state.phase == InstallPhase.IDLE


def test_last_result_reads_and_deletes_the_helpers_record(installs, updates_dir):
    updates_dir.mkdir(parents=True)
    record = {"ok": False, "version": "0.17.0", "problem": "busy", "detail": "in use"}
    (updates_dir / RESULT_FILE).write_text(json.dumps(record), encoding="utf-8")
    assert installs.last_result() == FailedUpdate("0.17.0", UpdateProblem.BUSY, "in use")
    assert not (updates_dir / RESULT_FILE).exists() and installs.last_result() is None


@pytest.mark.parametrize("content", ["not json", "[]", '{"problem": "made up"}'])
def test_an_unreadable_record_still_tells_of_a_failed_update(installs, updates_dir, content):
    updates_dir.mkdir(parents=True)
    (updates_dir / RESULT_FILE).write_text(content, encoding="utf-8")
    failed = installs.last_result()
    assert failed is not None and failed.problem == UpdateProblem.COPY
    assert not (updates_dir / RESULT_FILE).exists()


def test_clean_up_deletes_the_old_folder_and_stale_versions_but_keeps_a_newer_one(
    installs, installer, updates_dir, app_folder
):
    installer.left = app_folder.with_name(app_folder.name + ".previous")
    installer.left.mkdir()
    for version in ("0.16.0", "0.16.1", "0.17.0"):
        (updates_dir / version).mkdir(parents=True)
    installs.clean_up_now()
    assert not installer.left.exists()
    assert sorted(p.name for p in updates_dir.iterdir()) == ["0.17.0"]


@pytest.mark.regression
def test_clean_up_leaves_folders_that_are_not_versions(installs, updates_dir):
    """Every folder not named as a newer version was deleted, whatever it was."""
    (updates_dir / "notes").mkdir(parents=True)
    (updates_dir / "0.1.0").mkdir()
    installs.clean_up_now()
    assert sorted(p.name for p in updates_dir.iterdir()) == ["notes"]


def test_clean_up_runs_on_a_thread_of_its_own(installs, monkeypatch):
    started = []
    monkeypatch.setattr(threading.Thread, "start", lambda self: started.append(self.name))
    installs.clean_up()
    assert started == [CLEANUP_THREAD]


def test_a_folder_that_wont_delete_is_logged_and_left_for_the_next_start(installs, updates_dir, monkeypatch, caplog):
    (updates_dir / "0.16.0").mkdir(parents=True)

    def refuse(path):
        raise PermissionError("in use")

    monkeypatch.setattr("shutil.rmtree", refuse)
    with caplog.at_level(logging.WARNING, LOGGER):
        installs.clean_up_now()
    assert "tried again at the next start" in caplog.text and (updates_dir / "0.16.0").exists()


def test_a_listener_that_fails_is_logged_and_the_state_still_moves(installs, caplog):
    def broken():
        raise RuntimeError("listener bug")

    installs.subscribe(broken)
    with caplog.at_level(logging.ERROR, LOGGER):
        assert installs.prepare(release("0.17.0")).phase == InstallPhase.READY
    assert "update listener failed" in caplog.text


def test_a_stop_during_the_download_is_logged_quietly(installs, downloader, caplog):
    downloader.error = UpdateError(UpdateProblem.CANCELLED, "stopped")
    with caplog.at_level(logging.INFO, LOGGER):
        installs.prepare(release("0.17.0"))
    assert not [r for r in caplog.records if r.levelno >= logging.WARNING]


def test_a_record_that_wont_delete_is_still_read(installs, updates_dir, monkeypatch, caplog):
    from pathlib import Path

    updates_dir.mkdir(parents=True)
    (updates_dir / RESULT_FILE).write_text('{"version": "0.17.0", "problem": "copy"}', encoding="utf-8")
    monkeypatch.setattr(Path, "unlink", lambda *a, **k: (_ for _ in ()).throw(PermissionError("in use")))
    with caplog.at_level(logging.WARNING, LOGGER):
        assert installs.last_result().version == "0.17.0"
    assert "could not delete" in caplog.text


def test_an_updates_folder_that_cant_be_listed_is_logged(installs, updates_dir, monkeypatch, caplog):
    from pathlib import Path

    updates_dir.mkdir(parents=True)
    monkeypatch.setattr(Path, "iterdir", lambda self: (_ for _ in ()).throw(PermissionError("denied")))
    with caplog.at_level(logging.WARNING, LOGGER):
        installs.clean_up_now()
        assert UpdateInstall(FakeUpdateDownloader(), installs._installer, updates_dir, "0.16.1")._pending() is None
    assert "could not list" in caplog.text and "could not look for a prepared update" in caplog.text


def test_an_updates_folder_with_nothing_newer_prepared_offers_nothing(downloader, installer, updates_dir):
    (updates_dir / "0.16.0" / "app").mkdir(parents=True)
    (updates_dir / "0.16.0" / "app" / "bounty-board.exe").write_bytes(b"MZ")
    assert UpdateInstall(downloader, installer, updates_dir, "0.16.1").state.phase == InstallPhase.IDLE


def test_a_download_that_wont_stop_is_logged(installs, caplog):
    class Stuck:
        name = DOWNLOAD_THREAD

        def is_alive(self):
            return True

        def join(self, timeout):
            pass

    installs._thread = Stuck()
    with caplog.at_level(logging.ERROR, LOGGER):
        installs.stop()
    assert "did not stop within 10 s" in caplog.text


def test_with_no_updates_folder_yet_clean_up_and_stop_do_nothing(installs, installer, updates_dir):
    installs.clean_up_now()
    installs.stop()
    assert not updates_dir.exists() and installs._thread is None
