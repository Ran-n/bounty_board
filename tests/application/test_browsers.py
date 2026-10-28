#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 00:26:30.895435
Revised: 2026/10/28 10:35:15.732979

Which browser opens links: the sorted list, the saved choice, a choice that is
no longer installed, and launch failures.
"""

import logging
from pathlib import Path

import pytest

from bounty_board.application.browsers import Browsers
from bounty_board.application.ports.browsers import BrowserLaunchError, InstalledBrowser
from tests.fakes import FakeBrowserCatalog

FIREFOX = InstalledBrowser("FIREFOX.EXE", "Firefox", Path("C:/ff/firefox.exe"))
CHROME = InstalledBrowser("Google Chrome", "Google Chrome", Path("C:/gc/chrome.exe"))
BRAVE = InstalledBrowser("Brave", "brave", Path("C:/b/brave.exe"))


@pytest.fixture
def catalog():
    return FakeBrowserCatalog([FIREFOX, CHROME, BRAVE])


@pytest.fixture
def browsers(catalog, settings):
    return Browsers(catalog, settings)


def test_installed_is_sorted_by_name_ignoring_case(browsers):
    assert [b.name for b in browsers.installed()] == ["brave", "Firefox", "Google Chrome"]


def test_with_nothing_saved_links_use_the_default(browsers, catalog):
    assert browsers.chosen() is None and not browsers.missing()
    assert browsers.open("https://x.test") is False
    assert catalog.launched == []


def test_the_chosen_browser_opens_links(browsers, catalog):
    browsers.choose("FIREFOX.EXE")
    assert browsers.chosen() == FIREFOX
    assert browsers.open("https://x.test/a") is True
    assert catalog.launched == [("FIREFOX.EXE", "https://x.test/a")]


def test_a_saved_browser_that_is_gone_falls_back_and_warns_once(browsers, catalog, settings, caplog):
    settings.update(lambda s: setattr(s, "browser", "Opera"))
    with caplog.at_level(logging.WARNING, logger="bounty_board.application.browsers"):
        assert browsers.chosen() is None
        assert browsers.open("https://x.test") is False
    assert browsers.missing()
    assert catalog.launched == []
    warnings = [r for r in caplog.records if "not installed" in r.getMessage()]
    assert len(warnings) == 1 and "Opera" in warnings[0].getMessage()
    assert settings.current.browser == "Opera"  # kept for when it is reinstalled


def test_choose_saves_and_an_empty_key_clears(browsers, settings):
    browsers.choose("Brave")
    assert settings.current.browser == "Brave"
    browsers.choose("")
    assert settings.current.browser == "" and browsers.chosen() is None


def test_a_launch_failure_propagates(browsers, catalog):
    browsers.choose("FIREFOX.EXE")
    catalog.error = BrowserLaunchError("Firefox", "access denied")
    with pytest.raises(BrowserLaunchError, match="Firefox"):
        browsers.open("https://x.test")
