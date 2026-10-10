#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.765211
Revised: 2026/10/10 01:50:53.053547

The window: close behaviour (quit or hide to the tray), and window placement
restored at start and saved on the way out, and the thread-safe hooks that stop
reaching the page once the window is going away.
"""

import asyncio
from types import SimpleNamespace
from unittest.mock import AsyncMock

import flet as ft
import pytest

from bounty_board.ui.app import MIN_HEIGHT, MIN_WIDTH, DesktopApp
from bounty_board.ui.shell import Shell

pytestmark = pytest.mark.ui


@pytest.fixture
def window():
    return SimpleNamespace(
        width=None,
        height=None,
        left=None,
        top=None,
        maximized=False,
        minimized=False,
        visible=True,
        prevent_close=True,
        destroy=AsyncMock(),
    )


@pytest.fixture
def app(services, fake_page, window):
    fake_page.window = window
    desktop = DesktopApp(services, start_hidden=False)
    desktop._page = fake_page
    desktop._restore_placement(window)
    desktop._shell = Shell(fake_page, services)
    desktop._shell.start()
    return desktop


def event(kind):
    return SimpleNamespace(type=kind)


def test_close_quits_by_default_and_saves_state(app, window, services):
    app._shell._tabs[0][2]._search.value = "porto"
    asyncio.run(app._on_window_event(event(ft.WindowEventType.CLOSE)))
    window.destroy.assert_awaited_once()
    assert window.prevent_close is False
    assert services.settings.current.view.regionals.query == "porto"


def test_close_hides_to_the_tray_when_asked(app, window, services):
    services.settings.update(lambda s: setattr(s, "close_to_tray", True))
    asyncio.run(app._on_window_event(event(ft.WindowEventType.CLOSE)))
    window.destroy.assert_not_awaited()
    assert window.visible is False


def test_quit_runs_once(app, window):
    asyncio.run(app._quit())
    asyncio.run(app._quit())
    window.destroy.assert_awaited_once()


def test_default_placement_lets_the_os_place_the_window(window, services, fake_page):
    DesktopApp(services, start_hidden=False)._restore_placement(window)
    assert (window.width, window.height, window.left, window.top) == (1180, 820, None, None)
    assert (window.min_width, window.min_height) == (MIN_WIDTH, MIN_HEIGHT)


def test_saved_placement_is_restored_but_never_below_the_minimum(window, services):
    def saved(s):
        w = s.view.window
        w.width, w.height, w.left, w.top, w.maximized = 300.0, 900.0, 40.0, 50.0, True

    services.settings.update(saved)
    DesktopApp(services, start_hidden=False)._restore_placement(window)
    assert (window.width, window.height, window.left, window.top) == (MIN_WIDTH, 900.0, 40.0, 50.0)
    assert window.maximized is True


def test_moves_and_resizes_are_saved_on_close(app, window, services):
    window.width, window.height, window.left, window.top = 1400.0, 900.0, 25.0, 35.0
    asyncio.run(app._on_window_event(event(ft.WindowEventType.RESIZED)))
    asyncio.run(app._on_window_event(event(ft.WindowEventType.MOVED)))
    window.maximized = True
    window.width, window.height = 2560.0, 1400.0
    asyncio.run(app._on_window_event(event(ft.WindowEventType.MAXIMIZE)))
    asyncio.run(app._on_window_event(event(ft.WindowEventType.CLOSE)))
    placement = services.settings.current.view.window
    assert (placement.width, placement.height, placement.left, placement.top) == (1400.0, 900.0, 25.0, 35.0)
    assert placement.maximized is True


def test_a_failed_save_does_not_block_quitting(app, window, services, monkeypatch):
    def broken(change):
        raise OSError("disk full")

    monkeypatch.setattr(services.settings, "update", broken)
    asyncio.run(app._quit())
    window.destroy.assert_awaited_once()


def test_window_hooks_post_to_the_page_loop(app, fake_page):
    app.request_refresh()
    app.show()
    app.quit()
    assert [c.args[0] for c in fake_page.run_task.call_args_list] == [app._refresh, app._show, app._quit]


def test_refresh_after_the_window_closed_is_skipped(app, fake_page, caplog):
    fake_page.run_task.side_effect = RuntimeError("An attempt to fetch destroyed session.")
    with caplog.at_level("INFO", logger="bounty_board.ui.app"):
        app.request_refresh()  # from a worker thread: must not raise into the scheduler
    assert "window already closed" in caplog.text


def test_no_hook_reaches_the_page_once_quitting(app, fake_page):
    asyncio.run(app._quit())
    app.request_refresh()
    app.show()
    app.quit()
    fake_page.run_task.assert_not_called()


def test_hooks_before_the_window_exists_are_skipped(services):
    desktop = DesktopApp(services, start_hidden=False)
    desktop.request_refresh()
    desktop.show()
    desktop.quit()
