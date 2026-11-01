#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.765211
Revised: 2026/11/01 17:05:23.361585

The window: close behaviour (quit or hide to the tray), the Hide to tray
button, and window placement
restored at start and saved on the way out, and the thread-safe hooks that stop
reaching the page once the window is going away.
"""

import asyncio
from types import SimpleNamespace
from unittest.mock import AsyncMock

import flet as ft
import pytest

from bounty_board.ui import themes
from bounty_board.ui.app import MIN_HEIGHT, MIN_WIDTH, DesktopApp
from bounty_board.ui.shell import Shell
from tests.ui.conftest import walk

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
        to_front=AsyncMock(),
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


def test_hide_saves_state_and_hides_the_window(app, window, services):
    app._shell._tabs[0][2]._search.value = "vigo"
    window.width, window.height = 1300.0, 850.0
    asyncio.run(app._on_window_event(event(ft.WindowEventType.RESIZED)))
    asyncio.run(app._hide())
    assert window.visible is False
    assert services.settings.current.view.regionals.query == "vigo"
    assert services.settings.current.view.window.width == 1300.0


def test_hide_works_with_close_to_tray_off(app, window, services, caplog):
    assert services.settings.current.close_to_tray is False
    with caplog.at_level("INFO", logger="bounty_board.ui.app"):
        asyncio.run(app._hide())
    assert window.visible is False and window.prevent_close is True
    window.destroy.assert_not_awaited()
    assert "window hidden to the tray" in caplog.text


def test_hide_still_hides_when_saving_fails(app, window, services, monkeypatch, caplog):
    def broken(change):
        raise OSError("disk full")

    monkeypatch.setattr(services.settings, "update", broken)
    with caplog.at_level("ERROR", logger="bounty_board.ui.app"):
        asyncio.run(app._hide())
    assert window.visible is False
    assert "could not save the window state: disk full" in caplog.text


def test_show_after_hide_brings_the_window_back(app, window):
    asyncio.run(app._hide())
    asyncio.run(app._show())
    assert window.visible is True and window.minimized is False
    window.to_front.assert_awaited_once()


def test_closing_to_the_tray_logs_the_close(app, window, services, caplog):
    services.settings.update(lambda s: setattr(s, "close_to_tray", True))
    with caplog.at_level("INFO", logger="bounty_board.ui.app"):
        asyncio.run(app._on_window_event(event(ft.WindowEventType.CLOSE)))
    assert "window closed: still running in the tray" in caplog.text and window.visible is False


def test_hide_posts_to_the_page_loop(app, fake_page):
    app.hide()
    assert fake_page.run_task.call_args.args[0] == app._hide


def test_hide_after_quit_is_skipped(app, fake_page):
    asyncio.run(app._quit())
    app.hide()
    fake_page.run_task.assert_not_called()


def _hide_buttons(shell) -> list[ft.IconButton]:
    tip = "Hide to tray — keeps running and alerting; open it again from the tray icon"
    return [c for c in walk(shell.control) if isinstance(c, ft.IconButton) and c.tooltip == tip]


def test_header_has_hide_button_when_given(fake_page, services):
    hidden = []
    shell = Shell(fake_page, services, on_hide=lambda: hidden.append(True))
    (button,) = _hide_buttons(shell)
    assert button.icon == ft.Icons.SOUTH_EAST
    button.on_click(None)
    assert hidden == [True]


def test_header_has_no_hide_button_without_callback(fake_page, services):
    assert _hide_buttons(Shell(fake_page, services)) == []


def test_header_says_when_store_events_are_searched_on_their_own(fake_page, services):
    shell = Shell(fake_page, services)
    services.scheduler.trigger_stores_check()
    shell.refresh_status()
    assert shell._spinner.visible and shell._status.value == "Searching TCG+…"
    services.scheduler.run_once()
    shell.refresh_status()
    assert not shell._spinner.visible and shell._status.value != "Searching TCG+…"


def _main_page(fake_page):
    fake_page.window.on_event = None
    fake_page.add = lambda *controls: None
    fake_page.title = ""
    return fake_page


def test_main_hands_the_running_loop_to_on_loop(services, fake_page, window):
    fake_page.window = window
    loops = []
    desktop = DesktopApp(services, start_hidden=False, on_loop=loops.append)
    asyncio.run(desktop.main(_main_page(fake_page)))
    assert len(loops) == 1 and isinstance(loops[0], asyncio.AbstractEventLoop) and desktop.ready.is_set()


def test_main_without_on_loop_still_runs(services, fake_page, window):
    fake_page.window = window
    desktop = DesktopApp(services, start_hidden=False)
    asyncio.run(desktop.main(_main_page(fake_page)))
    assert desktop.ready.is_set()


def _themed_app(services, fake_page, window, theme: str):
    fake_page.window = window
    fake_page.controls = []
    fake_page.platform_brightness = ft.Brightness.DARK
    services.settings.update(lambda s: setattr(s, "theme", theme))
    desktop = DesktopApp(services, start_hidden=False)
    desktop._page, desktop._theme_id, desktop._language = fake_page, theme, "en"
    desktop._shell = Shell(fake_page, services)
    desktop._shell.start()
    return desktop


@pytest.fixture
def default_theme(fake_page):
    yield
    themes.apply(fake_page, themes.DEFAULT_THEME)


def test_a_theme_change_repaints_the_page_and_rebuilds_the_tab(services, fake_page, window, caplog, default_theme):
    desktop = _themed_app(services, fake_page, window, "gruvbox")
    services.settings.update(lambda s: setattr(s, "theme", "nord"))
    shell, rebuilt = desktop._shell, []
    shell.rerender = lambda: rebuilt.append(True)
    with caplog.at_level("INFO", logger="bounty_board.ui.app"):
        desktop._on_settings_change(services.settings.current)
    assert desktop._theme_id == "nord" and rebuilt == [True] and themes.active() is themes.NORD
    assert fake_page.bgcolor == themes.NORD.bg and "theme applied: nord" in caplog.text


@pytest.mark.parametrize(("theme", "retheme"), [("gruvbox", True), ("nord", False)])
def test_only_a_theme_following_the_system_repaints_when_the_system_brightness_changes(
    services, fake_page, window, default_theme, theme, retheme
):
    desktop = _themed_app(services, fake_page, window, theme)
    rebuilt = []
    desktop._shell.rerender = lambda: rebuilt.append(True)
    fake_page.platform_brightness = ft.Brightness.LIGHT
    desktop._on_brightness_change(None)
    assert bool(rebuilt) is retheme
    if retheme:
        assert themes.active() is themes.GRUVBOX_LIGHT


def test_the_window_gets_the_app_icon_when_there_is_one(services, fake_page, window, tmp_path):
    fake_page.window = window
    icon = tmp_path / "app.ico"
    asyncio.run(DesktopApp(services, start_hidden=False, icon=icon).main(_main_page(fake_page)))
    assert window.icon == str(icon)


def test_a_refresh_redraws_the_shell_and_the_page(app, fake_page):
    refreshed = []
    app._shell.refresh = lambda: refreshed.append(True)
    asyncio.run(app._refresh())
    assert refreshed == [True] and fake_page.update.called


def test_a_refresh_before_the_window_exists_does_nothing(services):
    asyncio.run(DesktopApp(services, start_hidden=False)._refresh())


def test_window_events_other_than_moves_and_close_are_ignored(app, window):
    asyncio.run(app._on_window_event(event(ft.WindowEventType.FOCUS)))
    window.destroy.assert_not_awaited()
    assert window.visible is True


def test_a_window_without_a_size_keeps_the_remembered_one_but_tracks_its_position(app, window):
    kept = (app._placement.width, app._placement.height)
    window.width = window.height = None
    window.left, window.top = 30.0, 40.0
    asyncio.run(app._on_window_event(event(ft.WindowEventType.MOVED)))
    assert (app._placement.width, app._placement.height) == kept
    assert (app._placement.left, app._placement.top) == (30.0, 40.0)


def test_the_window_state_is_saved_without_a_shell(services):
    desktop = DesktopApp(services, start_hidden=False)
    desktop._placement.width = 1500.0
    desktop._persist()
    assert services.settings.current.view.window.width == 1500.0
