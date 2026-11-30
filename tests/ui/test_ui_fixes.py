#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:23.091007
Revised: 2026/11/15 00:19:02.771008

Regression tests for UI defects: a settings write that fails is shown (not silently kept on screen), Settings'
home triggers a store search, diagnostics build off the UI, links that are not web addresses open nothing, and a
Map button never goes to Google Maps by itself.
"""

import logging
import threading
from types import SimpleNamespace
from unittest.mock import MagicMock

import flet as ft
import pytest

from bounty_board.application.browsers import Browsers
from bounty_board.ui import background
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.regionals import RegionalsView
from bounty_board.ui.views.settings import place_system
from bounty_board.ui.views.settings.fields import (
    int_setting,
    save_from_event,
    saver,
    switch_setting,
    text_setting,
)
from bounty_board.ui.views.stores import StoresView
from tests.ui.conftest import walk

pytestmark = pytest.mark.ui


@pytest.fixture(autouse=True)
def unmounted(monkeypatch):
    for kind in (ft.TextField, ft.Switch, ft.TextButton, ft.Dropdown):
        monkeypatch.setattr(kind, "update", lambda self: None)


@pytest.fixture
def broken_write(services, monkeypatch):
    def broken(change):
        raise PermissionError("denied")

    monkeypatch.setattr(services.settings, "update", broken)


def _shown(fake_page) -> str:
    return fake_page.show_dialog.call_args.args[0].content.value


# ------------------------------------------------------------- settings writes that fail


@pytest.mark.regression
def test_a_text_setting_that_cannot_be_saved_shows_why_and_is_not_marked_saved(services, broken_write, caplog):
    """``settings.update`` raised out of the field handler: nothing told the user the value was not kept."""
    field = text_setting("Host", "old", saver(services.settings, "email.smtp_host"))
    field.value = "new"
    with caplog.at_level(logging.ERROR, "bounty_board.ui.toolkit"):
        field.on_blur(None)
    assert field.error and field.error.startswith("Could not save the setting:")
    assert field.helper is None
    assert "could not save the settings" in caplog.text
    field.error = None
    field.on_blur(None)  # still unsaved: tried again, not skipped as "unchanged"
    assert field.error


@pytest.mark.regression
def test_a_number_setting_that_cannot_be_saved_shows_why(services, broken_write):
    field = int_setting("Port", 25, 1, 65535, saver(services.settings, "email.smtp_port"))
    field.value = "587"
    field.on_submit(None)
    assert field.error.startswith("Could not save the setting:")


@pytest.mark.regression
def test_a_switch_that_cannot_be_saved_flips_back_and_says_why(fake_page, services, broken_write, monkeypatch):
    monkeypatch.setattr(ft.Switch, "page", property(lambda self: fake_page))
    switch = switch_setting("Toast", False, saver(services.settings, "toast_enabled"))
    switch.value = True
    switch.on_change(SimpleNamespace(control=switch))
    assert switch.value is False and _shown(fake_page).startswith("Could not save the setting:")


def test_saving_works_as_before_when_the_write_succeeds(services):
    field = text_setting("Host", "old", saver(services.settings, "email.smtp_host"))
    field.value = "mail.test"
    field.on_blur(None)
    assert field.error is None and services.settings.current.email.smtp_host == "mail.test"


@pytest.mark.regression
def test_save_settings_tells_the_user_and_reports_failure(fake_page, services, broken_write, caplog):
    with caplog.at_level(logging.ERROR, "bounty_board.ui.toolkit"):
        saved = tk.save_settings(fake_page, services.settings, lambda s: None)
    assert saved is False and _shown(fake_page).startswith("Could not save the setting:")
    assert "could not save the settings" in caplog.text


def test_save_settings_succeeds_quietly(fake_page, services):
    assert tk.save_settings(fake_page, services.settings, lambda s: setattr(s, "debug_log", True)) is True
    fake_page.show_dialog.assert_not_called()


@pytest.mark.regression
def test_a_tab_filter_that_cannot_be_saved_is_shown_not_raised(fake_page, services, broken_write):
    """Every view called ``settings.update`` bare from its handlers: a refused write escaped the click."""
    view = RegionalsView(fake_page, services)
    view._save()
    assert _shown(fake_page).startswith("Could not save the setting:")


@pytest.mark.regression
def test_the_language_picker_goes_back_when_it_cannot_be_saved(fake_page, services, broken_write, monkeypatch):
    from bounty_board.ui.views.settings.appearance import language_picker

    picker = language_picker(services)
    before = picker.value
    picker.value = "de"
    monkeypatch.setattr(ft.Dropdown, "page", property(lambda self: fake_page))
    picker.on_select(SimpleNamespace(control=picker))
    assert picker.value == before and _shown(fake_page).startswith("Could not save the setting:")


# ------------------------------------------------------------- Settings home


def _home(fake_page, services):
    section = place_system.home_section(fake_page, services)
    field = next(c for c in walk(section) if isinstance(c, ft.TextField))
    return section, field


@pytest.mark.regression
def test_setting_home_in_settings_searches_the_store_events_now(fake_page, services, wired):
    """Only the Map set-home asked for a store search: Settings left the store events stale until the next
    scheduled check."""
    wired.geocoder.places["Vigo, Spain"] = (42.24, -8.72)
    services.settings.update(lambda s: setattr(s.stores, "enabled", True))
    _, field = _home(fake_page, services)
    field.value = "Vigo, Spain"
    field.on_submit(None)
    assert services.scheduler.checking_stores is True


def test_setting_home_leaves_the_search_alone_when_store_events_are_off(fake_page, services, wired):
    wired.geocoder.places["Vigo, Spain"] = (42.24, -8.72)
    services.settings.update(lambda s: setattr(s.stores, "enabled", False))
    _, field = _home(fake_page, services)
    field.value = "Vigo, Spain"
    field.on_submit(None)
    assert services.scheduler.checking_stores is False


def test_a_place_that_is_not_found_searches_nothing(fake_page, services, wired):
    services.settings.update(lambda s: setattr(s.stores, "enabled", True))
    _, field = _home(fake_page, services)
    field.value = "Nowhereville"
    field.on_submit(None)
    assert services.scheduler.checking_stores is False


# ------------------------------------------------------------- diagnostics


def _diagnostics_button(fake_page, services):
    section = place_system.system_section(fake_page, services)
    return next(c for c in walk(section) if isinstance(c, ft.TextButton) and c.content == "Save diagnostics…")


@pytest.mark.regression
def test_the_diagnostics_zip_is_built_off_the_ui_with_the_button_dimmed(fake_page, services, held_work, tmp_path):
    """The zip (database, logs) was built inside an async function on the event loop, freezing the window."""
    button = _diagnostics_button(fake_page, services)
    target = tmp_path / "d.zip"
    place_system.save_diagnostics(fake_page, services, target, button)
    assert button.disabled and not target.exists()
    assert [name for name, _ in held_work] == [place_system.DIAGNOSTICS_THREAD]
    held_work.run()
    assert target.exists() and not button.disabled
    assert _shown(fake_page).startswith("Diagnostics saved to")


@pytest.mark.regression
def test_a_diagnostics_bug_is_said_in_words_and_frees_the_button(fake_page, services, monkeypatch, tmp_path):
    def broken(target):
        raise ValueError("boom")

    monkeypatch.setattr(services.diagnostics, "build", broken)
    button = _diagnostics_button(fake_page, services)
    place_system.save_diagnostics(fake_page, services, tmp_path / "d.zip", button)
    assert not button.disabled
    assert _shown(fake_page) == "Something went wrong inside the app. The details are in the log."


# ------------------------------------------------------------- the shared helper


def test_work_behind_a_gate_runs_one_at_a_time(real_threads):
    gate = threading.BoundedSemaphore(1)
    inside, most, finished = [0], [0], threading.Semaphore(0)
    page = SimpleNamespace(run_task=lambda task: None)

    def work():
        inside[0] += 1
        most[0] = max(most[0], inside[0])
        threading.Event().wait(0.05)
        inside[0] -= 1
        finished.release()

    for i in range(3):
        background.run_off_ui(page, f"gated-{i}", work, lambda *_: None, gate=gate)
    for _ in range(3):
        assert finished.acquire(timeout=5)
    assert most[0] == 1


def test_a_label_names_the_work_in_the_log(caplog):
    page = SimpleNamespace(run_task=lambda task: None)
    with caplog.at_level(logging.WARNING, "bounty_board.ui.background"):
        background.run_off_ui(
            page, "thread", lambda: 1 / 0, lambda *_: None, expected=(ZeroDivisionError,), label="the read of event 7"
        )
    assert "the read of event 7 failed" in caplog.text


# ------------------------------------------------------------- links


@pytest.mark.regression
@pytest.mark.parametrize(
    "url", ["-flag", "file:///C:/Windows/win.ini", "ms-settings:", " https://x.test", "javascript:1"]
)
def test_a_link_that_is_not_a_web_address_opens_nothing(fake_page, url, caplog):
    """After a refused link the page launcher was still handed the same URL."""
    browsers = MagicMock(spec=Browsers)
    with caplog.at_level(logging.WARNING, "bounty_board.ui.toolkit"):
        tk.open_url(fake_page, browsers, url)
    browsers.open.assert_not_called()
    fake_page.run_task.assert_not_called()
    assert _shown(fake_page) == "This link was not opened: it is not a web address."
    assert "refused to open" in caplog.text


def test_a_web_link_still_opens(fake_page):
    browsers = MagicMock(spec=Browsers)
    browsers.open.return_value = False
    tk.open_url(fake_page, browsers, "https://example.test/a")
    fake_page.run_task.assert_called_once()


# ------------------------------------------------------------- Map buttons


@pytest.mark.regression
def test_a_map_button_with_no_map_wired_never_opens_google_maps(fake_page, services, caplog):
    """The default ``show_on_map`` opened Google Maps even for a venue with coordinates."""
    fake_page.run_task.reset_mock()
    with caplog.at_level(logging.WARNING, "bounty_board.ui.toolkit"):
        RegionalsView(fake_page, services)._show_on_map(SimpleNamespace(regional=SimpleNamespace(venue="Vigo")))
        StoresView(fake_page, services)._show_on_map(SimpleNamespace(event=SimpleNamespace(address="Vigo")))
    fake_page.run_task.assert_not_called()
    assert caplog.text.count("Map button was pressed") == 2


# ------------------------------------------------------------- a failed save from a control's event


def _failing_save(value):
    raise tk.SaveFailed("Could not save the settings: disk full")


def test_a_failed_save_without_a_restore_still_says_so(fake_page, caplog):
    event = SimpleNamespace(control=SimpleNamespace(page=fake_page))
    with caplog.at_level(logging.WARNING, "bounty_board.ui.toolkit"):
        save_from_event(_failing_save, "x", event)
    assert _shown(fake_page) == "Could not save the settings: disk full"
    assert any(r.levelno == logging.WARNING and "disk full" in r.getMessage() for r in caplog.records)


def test_a_failed_save_restores_the_control_and_says_nothing_when_it_is_off_the_page(fake_page):
    restored = []
    event = SimpleNamespace(control=SimpleNamespace(page=None))
    save_from_event(_failing_save, "x", event, restore=lambda: restored.append(True))
    assert restored == [True]
    fake_page.show_dialog.assert_not_called()


@pytest.mark.parametrize(("language", "expected"), [("en", "Standard, Extra"), ("ja", "Standard、Extra")])
def test_lists_are_joined_the_way_each_language_writes_them(language, expected):
    """An ASCII ", " was written into the code: a Japanese window listed things the English way."""
    from bounty_board import i18n
    from bounty_board.ui.formatting import listed

    i18n.choose(language)
    assert listed(["Standard", "Extra"]) == expected
