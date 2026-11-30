#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 00:26:30.971863
Revised: 2026/11/15 00:18:28.994259

Settings → System "Open links in": the browser list, saving the pick, the note
when the saved browser is gone, and links opening in the picked browser (or
the default, also when the picked one fails to start).
"""

from pathlib import Path
from types import SimpleNamespace

import flet as ft
import pytest

from bounty_board.application.ports.browsers import BrowserLaunchError, InstalledBrowser
from bounty_board.ui import toolkit as tk
from bounty_board.ui.picture_stage import enlarged_view
from bounty_board.ui.views.settings import SettingsView
from tests.ui.conftest import texts, walk

pytestmark = pytest.mark.ui

FIREFOX = InstalledBrowser("FIREFOX.EXE", "Firefox", Path("C:/ff/firefox.exe"))
BRAVE = InstalledBrowser("Brave", "Brave", Path("C:/b/brave.exe"))
MISSING_NOTE = "The browser you picked isn't installed any more. Links open in the Windows default browser."


@pytest.fixture
def installed(browser_catalog):
    browser_catalog.browsers = [FIREFOX, BRAVE]
    return browser_catalog


def picker(view):
    return next(c for c in walk(view.control) if isinstance(c, ft.Dropdown) and c.label == "Open links in")


def note(view):
    return next(c for c in walk(view.control) if isinstance(c, ft.Text) and c.value == MISSING_NOTE)


def select(dropdown, key):
    dropdown.value = key
    dropdown.on_select(SimpleNamespace(control=dropdown))


def settings_view(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    return view


def test_the_list_starts_with_the_default_then_browsers_by_name(fake_page, services, installed):
    dropdown = picker(settings_view(fake_page, services))
    assert [o.text for o in dropdown.options] == ["Windows default browser", "Brave", "Firefox"]
    assert dropdown.value == "default"


def test_picking_a_browser_saves_it_and_the_default_saves_empty(fake_page, services, installed):
    dropdown = picker(settings_view(fake_page, services))
    select(dropdown, "FIREFOX.EXE")
    assert services.settings.current.browser == "FIREFOX.EXE"
    assert picker(settings_view(fake_page, services)).value == "FIREFOX.EXE"
    select(dropdown, "default")
    assert services.settings.current.browser == ""


def test_the_missing_note_shows_only_when_the_saved_browser_is_gone(fake_page, services, installed):
    assert not note(settings_view(fake_page, services)).visible
    services.settings.update(lambda s: setattr(s, "browser", "Opera"))
    view = settings_view(fake_page, services)
    assert note(view).visible and picker(view).value == "default"
    select(picker(view), "Brave")
    assert not note(view).visible


def test_open_url_uses_the_chosen_browser(fake_page, services, installed):
    services.browsers.choose("Brave")
    tk.open_url(fake_page, services.browsers, "https://x.test/a")
    assert installed.launched == [("Brave", "https://x.test/a")]
    fake_page.run_task.assert_not_called()


def test_open_url_without_a_choice_uses_the_default(fake_page, services, installed):
    tk.open_url(fake_page, services.browsers, "https://x.test/a")
    assert installed.launched == []
    fake_page.run_task.assert_called_once()


def test_a_launch_failure_says_so_and_opens_in_the_default(fake_page, services, installed):
    services.browsers.choose("FIREFOX.EXE")
    installed.error = BrowserLaunchError("Firefox", "access denied")
    tk.open_url(fake_page, services.browsers, "https://x.test/a")
    snack = fake_page.show_dialog.call_args.args[0]
    assert texts(snack) == ["Couldn't open Firefox. Opened in the default browser instead."]
    fake_page.run_task.assert_called_once()


def test_open_in_browser_on_an_enlarged_picture_uses_the_chosen_browser(fake_page, services, installed):
    services.browsers.choose("Brave")
    view = enlarged_view(
        fake_page,
        services.browsers,
        "Playmat",
        ("https://x.test/p.png",),
        0,
        lambda url: url,
        on_close=lambda: None,
    )
    open_in_browser = next(c for c in walk(view) if isinstance(c, ft.TextButton))
    open_in_browser.on_click(None)
    assert installed.launched == [("Brave", "https://x.test/p.png")]
