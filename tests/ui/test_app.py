#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:46.765211
Revised: 2026/11/15 02:47:42.918012

The window: close behaviour (quit or hide to the tray), the Hide to tray
button, and window placement
restored at start and saved on the way out, and the thread-safe hooks that stop
reaching the page once the window is going away.
"""

import asyncio
import ctypes
import logging
from types import SimpleNamespace
from unittest.mock import AsyncMock

import flet as ft
import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.i18n import t
from bounty_board.ui import monitors as monitors_module
from bounty_board.ui import themes
from bounty_board.ui.app import MIN_HEIGHT, MIN_WIDTH, DesktopApp
from bounty_board.ui.monitors import Screen, connected_monitors, is_on_screen, logical
from bounty_board.ui.shell import Shell
from tests.ui.conftest import run_now, walk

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


def test_the_window_page_is_refused_until_the_window_opens(services):
    desktop = DesktopApp(services, start_hidden=False)
    with pytest.raises(RuntimeError, match="not open yet"):
        desktop._opened_page()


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
    assert app.quit() is True
    assert [c.args[0] for c in fake_page.run_task.call_args_list] == [app._refresh, app._show, app._quit]


def test_refresh_after_the_window_closed_is_skipped(app, fake_page, caplog):
    fake_page.run_task.side_effect = RuntimeError("An attempt to fetch destroyed session.")
    with caplog.at_level("INFO", logger="bounty_board.ui.app"):
        app.request_refresh()  # from a worker thread: must not raise into the scheduler
        assert app.quit() is False
    assert "window already closed" in caplog.text


def test_no_hook_reaches_the_page_once_quitting(app, fake_page):
    asyncio.run(app._quit())
    app.request_refresh()
    app.show()
    assert app.quit() is False
    fake_page.run_task.assert_not_called()


def test_hooks_before_the_window_exists_are_skipped(services):
    desktop = DesktopApp(services, start_hidden=False)
    desktop.request_refresh()
    desktop.show()
    assert desktop.quit() is False  # the caller (a stop signal) must end the start-up another way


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


class _Broken:
    """A settings save that fails in a way that is not a file error."""

    def __init__(self, error: Exception) -> None:
        self.error = error

    def __call__(self, change):
        raise self.error


@pytest.mark.regression
@pytest.mark.parametrize("error", [ValueError("bad"), RuntimeError("bug"), OSError("disk")])
@pytest.mark.parametrize("path", ["tray_quit", "window_close"])
def test_quitting_always_destroys_the_window_even_if_the_save_raises(
    app, window, services, monkeypatch, caplog, error, path
):
    """``_persist`` caught only OSError: any other exception escaped ``_quit`` after ``_quitting`` was set, so the
    window was never destroyed and every later quit was ignored."""
    monkeypatch.setattr(services.settings, "update", _Broken(error))
    with caplog.at_level("ERROR", logger="bounty_board.ui.app"):
        if path == "tray_quit":
            asyncio.run(app._quit())
        else:
            asyncio.run(app._on_window_event(event(ft.WindowEventType.CLOSE)))
    window.destroy.assert_awaited_once()
    assert window.prevent_close is False
    assert "could not save the window state" in caplog.text


@pytest.mark.regression
def test_hiding_still_hides_when_the_save_raises_a_bug(app, window, services, monkeypatch, caplog):
    """A non-OSError from the save escaped ``_hide`` before the window was hidden."""
    monkeypatch.setattr(services.settings, "update", _Broken(RuntimeError("bug")))
    with caplog.at_level("ERROR", logger="bounty_board.ui.app"):
        asyncio.run(app._hide())
    assert window.visible is False
    assert "could not save the window state" in caplog.text


@pytest.mark.regression
def test_a_language_change_keeps_unsaved_ui_state(app, services, fake_page):
    """``_relabel`` rebuilt the shell from settings without saving first, so unsaved state (the Regionals search,
    the map camera...) jumped back to the last saved one."""
    app._shell._tabs[0][2]._search.value = "lugo"
    app._language = "en"
    app._relabel()
    assert services.settings.current.view.regionals.query == "lugo"
    assert app._shell._tabs[0][2]._search.value == "lugo"


def _saved_at(services, left, top):
    def saved(s):
        w = s.view.window
        w.width, w.height, w.left, w.top = 1000.0, 700.0, left, top

    services.settings.update(saved)


SCREEN = [Screen(0, 0, 1920, 1080)]


@pytest.mark.regression
def test_a_position_on_an_unplugged_monitor_falls_back_to_the_default(window, services, caplog):
    """The remembered position was restored blindly: with the second monitor gone the window opened off-screen."""
    _saved_at(services, 2500.0, 100.0)
    desktop = DesktopApp(services, start_hidden=False, monitors=lambda: SCREEN)
    with caplog.at_level("WARNING", logger="bounty_board.ui.app"):
        desktop._restore_placement(window)
    assert (window.left, window.top) == (None, None)
    assert (desktop._placement.left, desktop._placement.top) == (None, None)
    assert "on no monitor" in caplog.text


@pytest.mark.parametrize(("left", "top"), [(100.0, 50.0), (-300.0, 50.0), (1000.0, 600.0)])
def test_a_position_mostly_on_a_monitor_is_kept(window, services, left, top):
    _saved_at(services, left, top)
    DesktopApp(services, start_hidden=False, monitors=lambda: SCREEN + [Screen(-1920, 0, 0, 1080)])._restore_placement(
        window
    )
    assert (window.left, window.top) == (left, top)


def test_a_position_is_kept_when_the_monitors_cannot_be_listed(window, services):
    _saved_at(services, 2500.0, 100.0)
    DesktopApp(services, start_hidden=False, monitors=list)._restore_placement(window)
    assert (window.left, window.top) == (2500.0, 100.0)


def test_is_on_screen_counts_the_share_of_the_window_on_any_monitor():
    two = [Screen(0, 0, 1000, 1000), Screen(1000, 0, 2000, 1000)]
    assert is_on_screen(800, 0, 400, 400, two)  # straddles two monitors
    assert not is_on_screen(900, 0, 400, 400, SCREEN[:0] + [Screen(0, 0, 1000, 1000)])  # 25% shown


def test_the_real_monitor_list_is_never_a_crash():
    assert isinstance(connected_monitors(), list)


def _windll(monkeypatch, user32=None, shcore=None, error: Exception | None = None):
    """A ``ctypes.windll`` whose ``user32`` and ``shcore`` are the ones given, or whose lookup raises ``error``."""

    class Windll:
        @property
        def user32(self):
            if error is not None:
                raise error
            return user32

        @property
        def shcore(self):
            return shcore

    monkeypatch.setattr(monitors_module.ctypes, "windll", Windll(), raising=False)


class _FakeUser32:
    """Lists ``rects`` (real pixels) through the callback, and records the DPI awareness asked for; plain
    functions, as the code sets ``argtypes`` on them like on ctypes functions."""

    def __init__(self, rects, listed=1, previous=1234):
        self.contexts = []

        def set_context(context):
            self.contexts.append(context)
            return previous if len(self.contexts) == 1 else 0

        def enumerate_monitors(_dc, _clip, callback, _data):
            for handle, (left, top, right, bottom) in enumerate(rects, start=1):
                rect = monitors_module.wintypes.RECT(left, top, right, bottom)
                callback(handle, None, ctypes.pointer(rect), 0)
            return listed

        self.SetThreadDpiAwarenessContext = set_context
        self.EnumDisplayMonitors = enumerate_monitors


def _fake_shcore(dpis):
    def get_dpi(monitor, _kind, dpi_x, _dpi_y):
        if dpis.get(monitor) is None:
            return -2147024809  # E_INVALIDARG
        dpi_x._obj.value = dpis[monitor]
        return 0

    return SimpleNamespace(GetDpiForMonitor=get_dpi)


@pytest.mark.regression
def test_each_monitor_is_measured_in_its_own_scale(monkeypatch):
    """Monitors were listed DPI-unaware, scaled by the main monitor's DPI, while the window's position is in the
    scale of the monitor it is on: on a 150% main monitor beside a 100% one, a window on the second was "off
    screen" and its position dropped."""
    user32 = _FakeUser32([(0, 0, 3840, 2160), (3840, 0, 5760, 1080)])
    _windll(monkeypatch, user32, _fake_shcore({1: 144, 2: 96}))
    assert connected_monitors() == [Screen(0, 0, 2560, 1440), Screen(3840, 0, 5760, 1080)]
    assert user32.contexts == [monitors_module.PER_MONITOR_AWARE_V2, 1234]  # the thread's awareness put back


def test_a_thread_whose_awareness_cannot_be_changed_is_left_alone(monkeypatch):
    """Windows refusing the per-monitor context (NULL back) leaves nothing to restore afterwards."""
    user32 = _FakeUser32([(0, 0, 1920, 1080)], previous=0)
    _windll(monkeypatch, user32, _fake_shcore({1: 96}))
    assert connected_monitors() == [Screen(0, 0, 1920, 1080)]
    assert user32.contexts == [monitors_module.PER_MONITOR_AWARE_V2]


def test_a_monitor_whose_scale_cannot_be_read_is_measured_unscaled(monkeypatch):
    _windll(monkeypatch, _FakeUser32([(0, 0, 1920, 1080)]), _fake_shcore({}))
    assert connected_monitors() == [Screen(0, 0, 1920, 1080)]


@pytest.mark.property
@given(
    st.integers(-20_000, 20_000),
    st.integers(-20_000, 20_000),
    st.integers(1, 20_000),
    st.integers(1, 20_000),
    st.sampled_from([96, 120, 144, 168, 192, 288]),
)
def test_logical_divides_by_the_monitors_scale(left, top, width, height, dpi):
    rect = Screen(left, top, left + width, top + height)
    got, scale = logical(rect, dpi), dpi / 96
    assert all(
        abs(g * scale - v) <= scale / 2 + 1e-9
        for g, v in zip(
            (got.left, got.top, got.right, got.bottom), (rect.left, rect.top, rect.right, rect.bottom), strict=True
        )
    )
    assert logical(rect, 0) == rect


def test_windows_listing_no_monitor_is_a_warning_and_an_empty_list(monkeypatch, caplog):
    user32 = _FakeUser32([], listed=0)
    _windll(monkeypatch, user32, _fake_shcore({}))
    with caplog.at_level(logging.WARNING, "bounty_board.ui.monitors"):
        assert connected_monitors() == []
    [record] = caplog.records
    assert record.levelno == logging.WARNING and "could not list the monitors" in record.getMessage()
    assert user32.contexts[-1] == 1234


@pytest.mark.parametrize("error", [AttributeError("no windll"), OSError("user32 unavailable")])
def test_a_system_without_user32_is_a_warning_and_an_empty_list(monkeypatch, caplog, error):
    _windll(monkeypatch, error=error)
    with caplog.at_level(logging.WARNING, "bounty_board.ui.monitors"):
        assert connected_monitors() == []
    [record] = caplog.records
    assert record.levelno == logging.WARNING and str(error) in record.getMessage()


def test_the_first_start_after_an_update_says_updated_to(services, fake_page, window, monkeypatch):
    fake_page.window = window
    monkeypatch.setattr(services.installs, "clean_up", lambda: None)
    asyncio.run(DesktopApp(services, start_hidden=False, updated_from="0.16.0").main(_main_page(fake_page)))
    assert fake_page.show_dialog.call_args.args[0].content.value == "Updated to 0.16.1"


def test_an_install_in_progress_refreshes_the_window(services, fake_page, window, monkeypatch):
    fake_page.window = window
    monkeypatch.setattr(services.installs, "clean_up", lambda: None)
    desktop = DesktopApp(services, start_hidden=False)
    asyncio.run(desktop.main(_main_page(fake_page)))
    posted = fake_page.run_task.call_count
    services.installs._notify()
    assert fake_page.run_task.call_count == posted + 1


def test_restart_to_update_quits_the_way_the_tray_does(services, fake_page, window, monkeypatch):
    fake_page.window = window
    monkeypatch.setattr(services.installs, "clean_up", lambda: None)
    desktop = DesktopApp(services, start_hidden=False)
    asyncio.run(desktop.main(_main_page(fake_page)))
    assert desktop._shell._actions._quit == desktop.quit


@pytest.mark.regression
def test_quitting_releases_everything_before_the_window_closes(services, fake_page, window):
    """The built app's process ends when its window closes, so the cleanup after ``ft.run`` never ran there: the
    scheduler, database and page window were left as they were, and the page window held the app folder."""
    order = []
    window.destroy = AsyncMock(side_effect=lambda: order.append("destroy"))
    fake_page.window = window
    desktop = DesktopApp(services, start_hidden=False, before_close=lambda: order.append("released"))
    desktop._page = fake_page
    asyncio.run(desktop._quit())
    assert order == ["released", "destroy"]


def test_hiding_releases_nothing(services, fake_page, window):
    released = []
    fake_page.window = window
    desktop = DesktopApp(services, start_hidden=False, before_close=lambda: released.append(1))
    desktop._page = fake_page
    asyncio.run(desktop._hide())
    assert released == []


def test_a_failed_release_is_logged_and_the_window_still_closes(services, fake_page, window, caplog):
    fake_page.window = window

    def broken():
        raise RuntimeError("tray stuck")

    desktop = DesktopApp(services, start_hidden=False, before_close=broken)
    desktop._page = fake_page
    with caplog.at_level(logging.ERROR, "bounty_board.ui.app"):
        asyncio.run(desktop._quit())
    window.destroy.assert_awaited_once()
    assert "releasing resources before closing failed" in caplog.text


@pytest.mark.regression
def test_a_session_that_ends_with_the_window_is_not_an_error(services, fake_page, window, caplog):
    """In the built app ``destroy`` raised "Session closed" on every quit, logged as an ERROR."""
    window.destroy = AsyncMock(side_effect=RuntimeError("Session closed"))
    fake_page.window = window
    desktop = DesktopApp(services, start_hidden=False)
    desktop._page = fake_page
    with caplog.at_level(logging.INFO, "bounty_board.ui.app"):
        asyncio.run(desktop._quit())
    assert "window closed (Session closed)" in caplog.text
    assert not [r for r in caplog.records if r.levelno >= logging.ERROR]


@pytest.mark.regression
def test_quit_asked_before_the_window_opened_closes_it_once_it_has(services, fake_page, window, caplog):
    """Quit from the tray in the first seconds was dropped without a word: the app stayed running."""
    fake_page.window = window
    desktop = DesktopApp(services, start_hidden=False)
    with caplog.at_level("INFO", logger="bounty_board.ui.app"):
        assert desktop.quit() is False
    assert "quit asked before the window opened" in caplog.text
    asyncio.run(desktop.main(fake_page))
    window.destroy.assert_awaited_once()
    assert window.prevent_close is False


def test_a_window_nobody_asked_to_quit_stays_open(services, fake_page, window):
    fake_page.window = window
    desktop = DesktopApp(services, start_hidden=False)
    asyncio.run(desktop.main(fake_page))
    window.destroy.assert_not_awaited()


@pytest.mark.regression
def test_a_licence_confirmed_twice_builds_the_tabs_once(app, fake_page, monkeypatch):
    """An activation answering while the background check reported the same built a second set of tabs and
    threw the first away."""
    shell = app._shell
    resumed = []
    monkeypatch.setattr(app._s.scheduler, "resume", lambda: resumed.append(True))
    app._unlock()
    assert app._shell is shell and resumed == []


def _run_on_loop(fake_page):
    """The page's ``run_task`` runs the coroutine at once, as the window's loop would."""
    fake_page.run_task = run_now


@pytest.mark.parametrize("path", ["window close", "tray quit", "close to tray, then tray quit"])
def test_every_quit_path_saves_the_window_state_before_the_close_step(services, fake_page, window, path):
    """Each way of quitting saves the window and tabs first, then runs the close step once (which flushes the
    settings file and releases the rest); the close step sees what was saved."""
    _run_on_loop(fake_page)
    seen = []
    fake_page.window = window
    desktop = DesktopApp(
        services, start_hidden=False, before_close=lambda: seen.append(services.settings.current.view.regionals.query)
    )
    desktop._page = fake_page
    desktop._restore_placement(window)
    desktop._shell = Shell(fake_page, services)
    desktop._shell.start()
    desktop._shell._tabs[0][2]._search.value = "porto"
    if path == "close to tray, then tray quit":
        services.settings.update(lambda s: setattr(s, "close_to_tray", True))
        asyncio.run(desktop._on_window_event(event(ft.WindowEventType.CLOSE)))
        assert seen == [] and window.visible is False
        services.settings.update(lambda s: setattr(s, "close_to_tray", False))
    if path == "window close":
        asyncio.run(desktop._on_window_event(event(ft.WindowEventType.CLOSE)))
    else:
        assert desktop.quit() is True
    assert seen == ["porto"]
    window.destroy.assert_awaited_once()


def test_a_failed_settings_write_is_told_on_the_loop_in_words(app, fake_page, services):
    """The change is in place; its file is not. The window says so, with the reason in words, and logs it."""
    _run_on_loop(fake_page)
    services.settings.subscribe_write_failed(app._on_write_failed)
    services.settings.fail_write(PermissionError(13, "Access is denied"))
    message = fake_page.show_dialog.call_args.args[0]
    assert message.content.value == t("settings.save_error", error=t("failure.os.denied"))


def test_nothing_is_told_once_the_window_is_closing(app, fake_page, window, services):
    _run_on_loop(fake_page)
    services.settings.subscribe_write_failed(app._on_write_failed)
    asyncio.run(app._quit())
    fake_page.show_dialog.reset_mock()
    services.settings.fail_write(OSError(28, "disk full"))
    fake_page.show_dialog.assert_not_called()
