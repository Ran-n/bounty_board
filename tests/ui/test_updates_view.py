#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:52.914174
Revised: 2026/11/23 08:01:44.454686

The new-version notice: Settings → Updates in each state (not checked, up to date, out, out with no signed
build, skipped, failed, checking), its buttons (Check now, Release notes, Skip this version, Don't skip) and the
header's notice that opens Settings at Updates; in the packaged app Install, its progress, Restart to update and
why an install failed, in the section and the header alike; and what the first start after an update says.
"""

import asyncio
import logging
import threading
from types import SimpleNamespace

import flet as ft
import pytest

from bounty_board import i18n
from bounty_board.application.ports.updates import ReleaseFeedError, ReleaseFeedLayoutError, UpdateError, UpdateProblem
from bounty_board.application.updates import MB, InstallPhase, InstallState
from bounty_board.domain.preferences import Settings
from bounty_board.ui import toolkit as tk
from bounty_board.ui.shell import SETTINGS_TAB, Shell
from bounty_board.ui.views.settings import SettingsView
from bounty_board.ui.views.settings.updates import (
    CHECK_THREAD,
    UPDATES_KEY,
    UpdateActions,
    UpdatesSection,
    announce_update,
    problem_text,
)
from tests.fakes import RELEASE_PAGE, release
from tests.ui.conftest import texts, walk

pytestmark = pytest.mark.ui


def _buttons(control) -> dict[str, ft.Control]:
    return {
        c.content: c
        for c in walk(control)
        if isinstance(c, ft.TextButton | ft.FilledTonalButton) and isinstance(c.content, str)
    }


def _result(section: UpdatesSection) -> ft.Text:
    return section._result


def _section(fake_page, services, on_change=lambda: None, quit_app=lambda: True) -> UpdatesSection:
    return UpdatesSection(fake_page, services, UpdateActions(fake_page, services, quit_app, on_change))


# ------------------------------------------------------------- the section's states


def test_before_any_check_it_says_so_and_offers_only_check_now(fake_page, services):
    section = _section(fake_page, services)
    assert "Version 0.16.1" in texts(section.control)
    assert _result(section).value == "Not checked yet"
    assert list(_buttons(section.control)) == ["Check now"]


def test_up_to_date_names_the_version_and_when_it_was_checked(fake_page, services, release_feed, clock):
    release_feed.result = release("0.16.1")
    services.updates.check()
    clock.advance(hours=2)
    section = _section(fake_page, services)
    assert _result(section).value == "Bounty Board 0.16.1 is up to date (checked 2 h ago)"
    assert _result(section).color == tk.MUTED and list(_buttons(section.control)) == ["Check now"]


def test_a_new_version_offers_release_notes_and_skip(fake_page, services):
    services.updates.check()
    section = _section(fake_page, services)
    assert _result(section).value == "Version 99.0.0 is out" and _result(section).color == tk.color("accent")
    assert list(_buttons(section.control)) == ["Check now", "Release notes", "Skip this version"]


def test_a_skipped_version_says_so_and_offers_dont_skip(fake_page, services, settings):
    services.updates.check()
    settings.update(lambda s: setattr(s.updates, "skipped", "99.0.0"))
    section = _section(fake_page, services)
    assert _result(section).value == "Version 99.0.0 is out (skipped)"
    assert list(_buttons(section.control)) == ["Check now", "Release notes", "Don't skip"]


def test_an_unsigned_new_version_says_no_build_yet_with_only_release_notes(fake_page, services, release_feed):
    release_feed.result = release("99.0.0", signed=False)
    services.updates.check()
    section = _section(fake_page, services)
    assert _result(section).value == "Version 99.0.0 is out, but has no build for this system yet"
    assert _result(section).color == tk.MUTED
    assert list(_buttons(section.control)) == ["Check now", "Release notes"]
    assert not section._primary.visible


@pytest.mark.parametrize(
    ("error", "words"),
    [
        (ReleaseFeedError("x: ConnectError"), "Couldn't reach GitHub. Check the internet connection"),
        (ReleaseFeedLayoutError("x: unexpected answer"), "GitHub sent an answer the app doesn't understand"),
    ],
    ids=["offline", "malformed"],
)
def test_a_failed_check_says_why_in_words_in_the_danger_colour(fake_page, services, release_feed, error, words):
    release_feed.result = error
    services.updates.check()
    shown = _result(_section(fake_page, services))
    assert shown.value.startswith(f"Couldn't check for updates: {words}") and shown.color == tk.color("danger")
    assert "ConnectError" not in shown.value and "x:" not in shown.value


def test_while_a_check_runs_check_now_is_dimmed(fake_page, services, held_work):
    section = _section(fake_page, services)
    section.check_now()
    assert _result(section).value == "Checking for a new version…" and section._check_now.disabled
    assert [name for name, _ in held_work] == [CHECK_THREAD]
    held_work.run()
    assert not section._check_now.disabled and _result(section).value == "Version 99.0.0 is out"


def test_check_now_works_with_the_switch_off(fake_page, services, settings, release_feed):
    settings.update(lambda s: setattr(s.updates, "check", False))
    section = _section(fake_page, services)
    _buttons(section.control)["Check now"].on_click(None)
    assert release_feed.calls == 1 and _result(section).value == "Version 99.0.0 is out"


def test_check_now_tells_the_header(fake_page, services):
    told = []
    section = _section(fake_page, services, on_change=lambda: told.append(services.updates.status.offered))
    section.check_now()
    assert told and told[-1] is not None and fake_page.update.called


def test_a_bug_in_check_now_is_shown_in_words_and_the_button_works_again(fake_page, services, monkeypatch):
    monkeypatch.setattr(services.updates, "check", lambda: 1 / 0)
    section = _section(fake_page, services)
    section.check_now()
    shown = fake_page.show_dialog.call_args.args[0].content.value
    assert shown == "Something went wrong inside the app. The details are in the log."
    assert not section._check_now.disabled


# ------------------------------------------------------------- the buttons


def test_skip_saves_the_version_and_hides_the_offer(fake_page, services, settings):
    told = []
    services.updates.check()
    section = _section(fake_page, services, on_change=lambda: told.append(1))
    _buttons(section.control)["Skip this version"].on_click(None)
    assert settings.current.updates.skipped == "99.0.0" and services.updates.status.offered is None
    assert "Don't skip" in _buttons(section.control) and told == [1]


def test_dont_skip_clears_the_setting_and_offers_it_again(fake_page, services, settings):
    services.updates.check()
    settings.update(lambda s: setattr(s.updates, "skipped", "99.0.0"))
    section = _section(fake_page, services)
    _buttons(section.control)["Don't skip"].on_click(None)
    assert settings.current.updates.skipped == "" and _result(section).value == "Version 99.0.0 is out"


def test_a_skip_that_cant_be_saved_says_so_and_keeps_the_offer(fake_page, services, settings, monkeypatch, caplog):
    services.updates.check()
    section = _section(fake_page, services)

    def refuse(_change):
        raise PermissionError("settings.json")

    monkeypatch.setattr(settings, "update", refuse)
    with caplog.at_level(logging.ERROR):
        _buttons(section.control)["Skip this version"].on_click(None)
    assert services.updates.status.offered is not None and "Skip this version" in _buttons(section.control)
    assert "Windows didn't allow it" in fake_page.show_dialog.call_args.args[0].content.value


def test_release_notes_open_the_release_page_in_the_chosen_browser(fake_page, services, monkeypatch):
    opened = []
    monkeypatch.setattr(tk, "open_url", lambda page, browsers, url: opened.append((browsers, url)))
    services.updates.check()
    _buttons(_section(fake_page, services).control)["Release notes"].on_click(None)
    assert opened == [(services.browsers, RELEASE_PAGE.format(version="99.0.0"))]


def test_the_switch_saves_the_setting(fake_page, services, settings):
    switch = next(c for c in walk(_section(fake_page, services).control) if isinstance(c, ft.Switch))
    assert switch.label == "Check for new versions" and switch.value is True
    switch.value = False
    switch.on_change(SimpleNamespace(control=switch))
    assert settings.current.updates.check is False


# ------------------------------------------------------------- in Settings, and the header


@pytest.mark.regression
def test_the_scroll_key_is_on_a_holder_that_outlives_rebuilds(fake_page, services):
    """The key sat on the section itself: Flet diffs a rebuilt control matched by key as frozen, so every redraw
    of the rebuilt section (Skip, Don't skip, a check) raised "Frozen controls cannot be updated"."""
    view = SettingsView(fake_page, services)
    view.refresh()
    holder, first = view._updates_holder, view._updates.control
    view.refresh()
    assert view._updates_holder is holder and holder.key == UPDATES_KEY
    assert holder.content is view._updates.control is not first and first.key is None
    assert holder in view._body.controls


def test_settings_lists_updates_right_after_system(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    titles = [c.value for c in walk(view.control) if isinstance(c, ft.Text) and c.value and c.value.isupper()]
    assert titles[-2:] == ["SYSTEM", "UPDATES"]


def test_the_header_shows_nothing_until_a_version_is_out(fake_page, services, release_feed):
    shell = Shell(fake_page, services)
    shell.start()
    assert not shell._update.visible
    release_feed.result = release("0.16.1")
    services.updates.check()
    shell.refresh_status()
    assert not shell._update.visible


def test_the_header_shows_the_new_version_in_the_accent_colour(fake_page, services):
    shell = Shell(fake_page, services)
    shell.start()
    services.updates.check()
    shell.refresh_status()
    assert shell._update.visible and shell._update.content == "Version 99.0.0 is out"
    assert shell._update.icon == ft.Icons.SYSTEM_UPDATE
    assert shell._update.style.color[ft.ControlState.DEFAULT] == tk.color("accent")


def test_a_skipped_version_leaves_the_header(fake_page, services, settings):
    shell = Shell(fake_page, services)
    services.updates.check()
    shell.refresh_status()
    settings.update(lambda s: setattr(s.updates, "skipped", "99.0.0"))
    shell.refresh_status()
    assert not shell._update.visible


def test_an_unsigned_new_version_leaves_the_header_empty(fake_page, services, release_feed):
    release_feed.result = release("99.0.0", signed=False)
    shell = Shell(fake_page, services)
    services.updates.check()
    shell.refresh_status()
    assert not shell._update.visible


def test_clicking_the_notice_opens_settings_scrolled_to_updates(fake_page, services, settings):
    shell = Shell(fake_page, services)
    shell.start()
    services.updates.check()
    shell.refresh_status()
    shell._update.on_click(None)
    assert shell._index == SETTINGS_TAB and shell._rail.selected_index == SETTINGS_TAB
    assert settings.current.view.tab == "settings"
    view = shell._tabs[SETTINGS_TAB][2]
    assert fake_page.run_task.call_args.args == (view.scroll_to_updates,)


def test_scroll_to_updates_targets_the_section_key(fake_page, services, monkeypatch):
    view = SettingsView(fake_page, services)
    view.refresh()
    asked = []

    async def scroll_to(**kwargs):
        asked.append(kwargs)

    monkeypatch.setattr(view._body, "scroll_to", scroll_to)
    asyncio.run(view.scroll_to_updates())
    assert asked == [{"scroll_key": UPDATES_KEY, "duration": 300}]


def test_skipping_in_settings_hides_the_header_notice_at_once(fake_page, services):
    shell = Shell(fake_page, services)
    shell.start()
    services.updates.check()
    shell.open_updates()
    view = shell._tabs[SETTINGS_TAB][2]
    _buttons(view._updates.control)["Skip this version"].on_click(None)
    assert not shell._update.visible


def test_a_background_check_redraws_the_open_updates_section(fake_page, services):
    shell = Shell(fake_page, services)
    shell.start()
    shell.open_updates()
    view = shell._tabs[SETTINGS_TAB][2]
    assert view._updates._result.value == "Not checked yet"
    services.updates.check()
    shell.refresh()  # the scheduler's notify: Settings isn't rebuilt, its Updates section is redrawn
    assert view._updates._result.value == "Version 99.0.0 is out"


def test_a_fresh_settings_has_the_check_on(fake_page):
    assert Settings().updates.check is True and Settings().updates.skipped == ""


# ------------------------------------------------------------- installing (packaged app)


@pytest.fixture
def packaged(installer, tmp_path):
    """The app runs from a built folder: a new version with its zip can be installed."""
    installer.app = tmp_path / "Bounty Board"
    installer.app.mkdir()
    return installer


def _primary(section: UpdatesSection) -> ft.FilledButton | None:
    return section._primary.controls[0] if section._primary.controls else None


def test_from_source_there_is_no_install_button(fake_page, services):
    services.updates.check()
    section = _section(fake_page, services)
    assert _primary(section) is None and not section._primary.visible


def test_packaged_a_new_version_offers_install_on_its_own_row(fake_page, services, packaged):
    services.updates.check()
    button = _primary(_section(fake_page, services))
    assert isinstance(button, ft.FilledButton) and button.content == "Install 99.0.0" and not button.disabled


def test_a_release_without_its_zip_offers_no_install(fake_page, services, packaged, release_feed):
    release_feed.result = release("99.0.0", installable=False)
    services.updates.check()
    assert _primary(_section(fake_page, services)) is None


def test_install_downloads_with_progress_then_offers_restart(fake_page, services, packaged, downloader):
    services.updates.check()
    seen = []
    section = _section(fake_page, services)
    services.installs.subscribe(lambda: (section.render(), seen.append(_primary(section).content)))
    downloader.hold = threading.Event()
    _primary(section).on_click(None)
    assert services.installs.state.busy
    downloader.hold.set()
    services.installs._thread.join(5)
    assert "Downloading 99.0.0… 50%" in seen
    assert _primary(section).content == "Restart to update"
    assert section._install_line.value.startswith("Version 99.0.0 is downloaded and checked")


@pytest.mark.parametrize(
    ("phase", "label"),
    [(InstallPhase.CHECKING_FOLDER, "Preparing 99.0.0…"), (InstallPhase.DOWNLOADING, "Downloading 99.0.0… 40%")],
)
def test_while_preparing_the_button_is_dimmed_and_says_how_far(fake_page, services, packaged, phase, label):
    services.updates.check()
    services.installs._state = InstallState(phase, "99.0.0", done=400, total=1000)
    button = _primary(_section(fake_page, services))
    assert button.content == label and button.disabled


def test_without_a_size_the_download_counts_megabytes(fake_page, services, packaged):
    services.installs._state = InstallState(InstallPhase.DOWNLOADING, "99.0.0", done=12 * MB)
    assert _primary(_section(fake_page, services)).content == "Downloading 99.0.0… 12 MB"


@pytest.mark.parametrize(
    ("problem", "words"),
    [
        (UpdateProblem.DAMAGED, "the download is damaged (checksum mismatch). Try again."),
        (UpdateProblem.NO_EXE, "the download doesn't contain bounty-board.exe."),
        (UpdateProblem.UNREACHABLE, "the download didn't come through."),
        (UpdateProblem.UNSIGNED, "this update isn't signed by Bounty Board, so it wasn't installed."),
    ],
)
def test_a_failed_install_says_why_and_offers_install_again(fake_page, services, packaged, problem, words):
    services.updates.check()
    services.installs._state = InstallState(InstallPhase.FAILED, "99.0.0", problem=problem)
    section = _section(fake_page, services)
    line = section._install_line
    assert line.visible and line.value.startswith(f"Couldn't install version 99.0.0: {words}")
    assert line.color == tk.color("danger") and _primary(section).content == "Install 99.0.0"


def test_a_folder_that_cant_be_written_is_named(fake_page, services, packaged, tmp_path):
    services.updates.check()
    folder = tmp_path / "Program Files" / "Bounty Board"
    services.installs._state = InstallState(
        InstallPhase.FAILED, "99.0.0", folder=folder, problem=UpdateProblem.NOT_WRITABLE
    )
    assert f"can't update the app folder {folder}" in _section(fake_page, services)._install_line.value


def test_a_download_stopped_by_quitting_shows_no_error(fake_page, services, packaged):
    services.updates.check()
    services.installs._state = InstallState(InstallPhase.FAILED, "99.0.0", problem=UpdateProblem.CANCELLED)
    assert not _section(fake_page, services)._install_line.visible


def test_every_problem_has_words_in_every_language(services):
    for problem in UpdateProblem:
        assert problem_text(InstallState(InstallPhase.FAILED, "1.0.0", problem=problem))


@pytest.mark.parametrize(
    ("code", "words"),
    [
        ("en", "this update isn't signed by Bounty Board, so it wasn't installed."),
        ("de", "dieses Update ist nicht von Bounty Board signiert, deshalb wurde es nicht installiert."),
    ],
)
def test_an_unsigned_update_is_refused_in_words_the_user_reads(code, words):
    i18n.choose(code)
    assert problem_text(InstallState(InstallPhase.FAILED, "99.0.0", problem=UpdateProblem.UNSIGNED)) == words


def test_restart_to_update_starts_the_helper_then_quits(fake_page, services, packaged):
    services.updates.check()
    services.installs.prepare(services.updates.status.offered)
    quits = []
    section = _section(fake_page, services, quit_app=lambda: packaged.order.append("quit") or quits.append(1) or True)
    _primary(section).on_click(None)
    assert packaged.order == ["helper", "quit"] and quits == [1]


def test_a_helper_that_wont_start_says_so_and_the_app_keeps_running(fake_page, services, packaged):
    services.updates.check()
    services.installs.prepare(services.updates.status.offered)
    packaged.error = UpdateError(UpdateProblem.START, "Access is denied")
    quits = []
    section = _section(fake_page, services, quit_app=lambda: quits.append(1) or True)
    _primary(section).on_click(None)
    shown = fake_page.show_dialog.call_args.args[0].content.value
    assert shown == "Couldn't install version 99.0.0: the update couldn't be started. The details are in the log."
    assert quits == [] and _primary(section).content == "Install 99.0.0"


def test_the_header_offers_install_and_starts_it(fake_page, services, packaged, downloader):
    shell = Shell(fake_page, services, on_quit=lambda: True)
    shell.start()
    services.updates.check()
    shell.refresh_status()
    assert shell._update.content == "Install 99.0.0"
    downloader.hold = threading.Event()
    shell._update.on_click(None)
    assert services.installs.state.busy and shell._index != SETTINGS_TAB
    shell.refresh_status()
    assert shell._update.disabled and shell._update.content.startswith("Downloading…")
    downloader.hold.set()
    services.installs._thread.join(5)
    shell.refresh_status()
    assert shell._update.content == "Restart to update" and not shell._update.disabled


def test_the_header_restarts_when_ready(fake_page, services, packaged):
    quits = []
    shell = Shell(fake_page, services, on_quit=lambda: quits.append(1) or True)
    services.updates.check()
    services.installs.prepare(services.updates.status.offered)
    shell.refresh_status()
    shell._update.on_click(None)
    assert quits == [1] and packaged.started


def test_after_a_failed_install_the_header_opens_settings_to_say_why(fake_page, services, packaged):
    shell = Shell(fake_page, services)
    shell.start()
    services.updates.check()
    services.installs._state = InstallState(InstallPhase.FAILED, "99.0.0", problem=UpdateProblem.DAMAGED)
    shell.refresh_status()
    assert shell._update.content == "Version 99.0.0 is out"
    shell._update.on_click(None)
    assert shell._index == SETTINGS_TAB


def test_from_source_the_header_only_tells_and_opens_settings(fake_page, services):
    shell = Shell(fake_page, services)
    shell.start()
    services.updates.check()
    shell.refresh_status()
    assert shell._update.content == "Version 99.0.0 is out"
    shell._update.on_click(None)
    assert shell._index == SETTINGS_TAB and not services.installs.state.busy


# ------------------------------------------------------------- the first start after an update


def test_the_first_start_after_an_update_says_so_once(fake_page, services, monkeypatch):
    cleaned = []
    monkeypatch.setattr(services.installs, "clean_up", lambda: cleaned.append(1))
    announce_update(fake_page, services, "0.16.0")
    assert fake_page.show_dialog.call_args.args[0].content.value == "Updated to 0.16.1" and cleaned == [1]


def test_a_start_after_a_failed_update_says_why(fake_page, services, tmp_path, monkeypatch):
    monkeypatch.setattr(services.installs, "clean_up", lambda: None)
    (tmp_path / "updates").mkdir()
    (tmp_path / "updates" / "result.json").write_text(
        '{"ok": false, "version": "0.17.0", "problem": "busy", "detail": "in use"}', encoding="utf-8"
    )
    announce_update(fake_page, services, None)
    shown = fake_page.show_dialog.call_args.args[0].content
    assert shown.value.startswith("The update to 0.17.0 failed: the app folder was in use")
    assert not (tmp_path / "updates" / "result.json").exists()


def test_an_ordinary_start_says_nothing_but_still_cleans_up(fake_page, services, monkeypatch):
    cleaned = []
    monkeypatch.setattr(services.installs, "clean_up", lambda: cleaned.append(1))
    announce_update(fake_page, services, None)
    assert not fake_page.show_dialog.called and cleaned == [1]


def test_the_header_counts_megabytes_when_the_size_is_unknown(fake_page, services, packaged):
    services.installs._state = InstallState(InstallPhase.DOWNLOADING, "99.0.0", done=7 * MB)
    assert UpdateActions(fake_page, services).header_label() == "Downloading… 7 MB"


def test_install_with_nothing_offered_does_nothing(fake_page, services, packaged, caplog):
    with caplog.at_level(logging.WARNING):
        UpdateActions(fake_page, services).install()
    assert services.installs.state.phase == InstallPhase.IDLE and "no version offered" in caplog.text


def test_restart_with_nothing_ready_shows_nothing(fake_page, services, packaged):
    UpdateActions(fake_page, services).restart()
    assert not fake_page.show_dialog.called and fake_page.update.called


def test_a_dont_skip_that_cant_be_saved_keeps_the_skip(fake_page, services, settings, monkeypatch):
    services.updates.check()
    settings.update(lambda s: setattr(s.updates, "skipped", "99.0.0"))
    section = _section(fake_page, services)

    def refuse(_change):
        raise PermissionError("settings.json")

    monkeypatch.setattr(settings, "update", refuse)
    _buttons(section.control)["Don't skip"].on_click(None)
    assert settings.current.updates.skipped == "99.0.0" and "Don't skip" in _buttons(section.control)


def test_a_failed_install_is_told_once_however_often_the_window_redraws(fake_page, services, packaged, downloader):
    shell = Shell(fake_page, services)
    shell.start()
    services.updates.check()
    downloader.error = UpdateError(UpdateProblem.DAMAGED, "checksum mismatch")
    services.installs.prepare(services.updates.status.offered)
    shell.refresh_status()
    shell.refresh_status()
    shown = [c.args[0].content.value for c in fake_page.show_dialog.call_args_list]
    assert shown == ["Couldn't install version 99.0.0: the download is damaged (checksum mismatch). Try again."]


def test_a_download_stopped_by_quitting_is_not_told(fake_page, services, packaged):
    shell = Shell(fake_page, services)
    services.installs._state = InstallState(InstallPhase.FAILED, "99.0.0", problem=UpdateProblem.CANCELLED)
    shell.refresh_status()
    assert not fake_page.show_dialog.called
