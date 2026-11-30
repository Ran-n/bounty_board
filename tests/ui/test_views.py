#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:18.709697
Revised: 2026/11/15 00:19:06.047107
"""

import asyncio
from types import SimpleNamespace
from unittest.mock import AsyncMock, MagicMock

import flet as ft
import pytest

from bounty_board.application.ports.store import RunOutcome
from bounty_board.domain.geo import Coordinates, Place
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.shell import SETTINGS_TAB, Shell
from bounty_board.ui.views.alerts import AlertsView
from bounty_board.ui.views.events import EventsView
from bounty_board.ui.views.map import MapView
from bounty_board.ui.views.products import ProductsView
from bounty_board.ui.views.regionals import RegionalsView
from bounty_board.ui.views.settings import SettingsView
from tests.ui.conftest import SavePicker, texts, walk

pytestmark = pytest.mark.ui


@pytest.mark.parametrize("view_cls", [RegionalsView, EventsView, ProductsView, MapView, AlertsView, SettingsView])
def test_every_view_builds_on_an_empty_database(view_cls, fake_page, services):
    view = view_cls(fake_page, services)
    view.refresh()
    assert view.control is not None


def test_regionals_list_filters_and_chips(fake_page, services, seeded):
    view = RegionalsView(fake_page, services)
    view.refresh()
    shown = texts(view.control)
    assert "Porto, Portugal" in shown and "Bordeaux, France" in shown and "Sydney, Australia" not in shown
    assert "2 of 3 tournaments" in shown

    oceania = next(c for c in walk(view.control) if isinstance(c, ft.Chip) and c.label == "Oceania")
    oceania.on_select(None)
    assert "Sydney, Australia" in texts(view.control)
    fake_page.update.assert_called()

    view._search.value = "bordeaux"
    view._search.on_change(None)
    shown = texts(view.control)
    assert "Bordeaux, France" in shown and "Porto, Portugal" not in shown and "1 of 3 tournaments" in shown


def test_regionals_distance_filter_disabled_without_home(fake_page, services, seeded):
    view = RegionalsView(fake_page, services)
    view.refresh()
    assert view._distance.disabled and "home location" in view._distance.tooltip


def test_regional_card_actions(fake_page, services, seeded):
    view = RegionalsView(fake_page, services)
    view.refresh()
    register = next(c for c in walk(view.control) if isinstance(c, ft.FilledTonalButton))
    register.on_click(None)
    fake_page.run_task.assert_called()  # launch_url scheduled on the page loop
    assert any(isinstance(c, ft.Container) and c.content is not None for c in walk(view.control))


def test_events_view_cards_and_search(fake_page, services, seeded):
    view = EventsView(fake_page, services)
    view.refresh()
    assert "Fest London" in texts(view.control)
    view._search.value = "fest"
    view._changed(None)
    assert "Regionals A" not in texts(view.control)


def test_map_shows_every_region_and_counts_unlocated(fake_page, services, seeded):
    view = MapView(fake_page, services)
    view.refresh()
    assert "3 not located yet" in view._status.value  # Oceania too: the map ignores followed regions


def test_map_frames_all_pins_and_home(fake_page, services, seeded, uow, clock):
    with uow() as u:
        u.venues.put("Porto, Portugal", Place(Coordinates(41.15, -8.61)), clock())
        u.venues.put("Bordeaux, France", Place(Coordinates(44.84, -0.58)), clock())

    def set_home(s):
        s.home.label, s.home.latitude, s.home.longitude = "Madrid", 40.42, -3.70

    services.settings.update(set_home)
    view = MapView(fake_page, services)
    view.refresh()
    fit = view._holder.content.initial_camera_fit
    assert fit is not None and len(fit.coordinates) == 3


def test_map_without_pins_has_no_camera_fit(fake_page, services):
    view = MapView(fake_page, services)
    view.refresh()
    assert view._holder.content.initial_camera_fit is None


def test_alerts_view_lists_and_sends_test(fake_page, services, seeded):
    view = AlertsView(fake_page, services)
    view.refresh()
    assert any("Watching 2 events" in t for t in texts(view.control))
    view._send_test(None)
    message = fake_page.show_dialog.call_args.args[0]
    assert isinstance(message, ft.SnackBar) and "Test sent on: fake" in message.content.value
    view._mark_all_read(None)
    assert services.board.unread_count() == 0 and view._mark_read.disabled


def test_alerts_entry_expands_in_place(fake_page, services, seeded):
    view = AlertsView(fake_page, services)
    view.refresh()
    entry = view._list.controls[0]
    entry.on_click(None)
    assert any("Upcoming tournaments" in t for t in texts(view._list.controls[0]))


def test_settings_theme_swatch_and_switch_save(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    nord = next(c for c in walk(view.control) if isinstance(c, ft.OutlinedButton) and c.tooltip == "Use Nord")
    nord.on_click(None)
    assert services.settings.current.theme == "nord"
    toggle = next(
        c for c in walk(view.control) if isinstance(c, ft.Switch) and c.label == "Reminder before a tournament"
    )
    toggle.value = False
    toggle.on_change(SimpleNamespace(control=toggle))
    assert services.settings.current.alerts.reminders is False


def test_settings_entered_only_reminders_switch_saves(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    label = "Remind only for events I'm going to or entered in"
    toggle = next(c for c in walk(view.control) if isinstance(c, ft.Switch) and c.label == label)
    assert toggle.value is False
    toggle.value = True
    toggle.on_change(SimpleNamespace(control=toggle))
    assert services.settings.current.alerts.reminders_entered_only is True


def test_settings_sections_run_from_where_and_what_to_alerts_to_the_app(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    order = ["HOME LOCATION", "FOLLOWING", "STORE EVENTS", "ALERTS", "NOTIFICATIONS", "APPEARANCE", "SYSTEM"]
    assert [t for t in texts(view.control) if t in order] == order


def test_settings_alert_switches_share_a_grid_of_columns(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    grid = next(
        c
        for c in walk(view.control)
        if isinstance(c, ft.ResponsiveRow)
        and any(isinstance(s, ft.Switch) and s.label == "New products" for s in walk(c))
    )
    labels = [s.label for s in walk(grid) if isinstance(s, ft.Switch)]
    assert labels[:3] == ["New event pages", "New tournaments in my regions", "New products"]
    assert "Registration opening" in labels
    assert all(cell.col == {"xs": 12, "md": 6, "xl": 4} for cell in grid.controls)


def test_settings_region_chips(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    chip = next(c for c in walk(view.control) if isinstance(c, ft.Chip) and c.label == "Oceania")
    chip.on_select(None)
    assert services.settings.current.regions == ["Europe", "Oceania"]


def test_shell_navigates_and_shows_status(fake_page, services, seeded):
    shell = Shell(fake_page, services)
    shell.start()
    assert shell._title.value == "Tournaments" and shell._status.value.startswith("Checked")
    for index in range(len(shell._tabs)):
        shell._navigate(SimpleNamespace(control=SimpleNamespace(selected_index=index)))
    assert shell._index == SETTINGS_TAB
    shell.refresh()  # Settings tab is left untouched
    shell.check_now()
    assert shell._check.disabled and shell._spinner.visible


def test_visited_tabs_stay_in_the_page_and_only_the_open_one_shows(fake_page, services, seeded):
    shell = Shell(fake_page, services)
    shell.start()
    assert len(shell._content.controls) == 1
    shell._navigate(SimpleNamespace(control=SimpleNamespace(selected_index=SETTINGS_TAB)))
    tournaments, settings = shell._content.controls
    assert not tournaments.visible and settings.visible
    assert settings.content is shell._tabs[SETTINGS_TAB][2].control
    shell._navigate(SimpleNamespace(control=SimpleNamespace(selected_index=0)))
    assert shell._content.controls == [tournaments, settings]
    assert tournaments.visible and not settings.visible


def test_hidden_tabs_are_left_out_of_page_updates(fake_page, services, seeded):
    """Flet skips an isolated control's children when diffing the page: only the open tab is diffed."""
    shell = Shell(fake_page, services)
    shell.start()
    shell._navigate(SimpleNamespace(control=SimpleNamespace(selected_index=SETTINGS_TAB)))
    tournaments, settings = shell._content.controls
    assert tournaments.is_isolated() and not settings.is_isolated()
    shell._navigate(SimpleNamespace(control=SimpleNamespace(selected_index=0)))
    assert not tournaments.is_isolated() and settings.is_isolated()


def test_badges_use_active_theme_colours(fake_page, services, seeded):
    themes.apply(fake_page, "gruvbox_light")
    view = RegionalsView(fake_page, services)
    view.refresh()
    new_badge = next(
        c for c in walk(view.control) if isinstance(c, ft.Container) and c.tooltip and "First seen" in c.tooltip
    )
    assert new_badge.bgcolor == themes.GRUVBOX_LIGHT.tint("new")
    assert new_badge.content.color == themes.GRUVBOX_LIGHT.ink("new")
    themes.apply(fake_page, "gruvbox")


def test_tournament_type_is_an_outlined_tag_not_a_status_colour(fake_page, services, seeded):
    view = RegionalsView(fake_page, services)
    view.refresh()
    tag = next(c for c in walk(view.control) if isinstance(c, ft.Container) and c.tooltip == "Tournament type")
    assert tag.bgcolor is None and tag.border is not None


# ------------------------------------------------- settings: logs and diagnostics


def _system(fake_page, services):
    view = SettingsView(fake_page, services)
    view.refresh()
    return view


def _button(view, text):
    return next(c for c in walk(view.control) if isinstance(c, ft.TextButton) and c.content == text)


def test_debug_log_switch_saves(fake_page, services):
    view = _system(fake_page, services)
    switch = next(c for c in walk(view.control) if isinstance(c, ft.Switch) and c.label.startswith("Detailed log"))
    assert not switch.disabled and switch.value is False
    switch.value = True
    switch.on_change(SimpleNamespace(control=switch))
    assert services.settings.current.debug_log is True


def test_debug_log_switch_disabled_under_log_level_env(fake_page, services):
    from dataclasses import replace

    view = _system(fake_page, replace(services, log_level_env="WARNING"))
    switch = next(c for c in walk(view.control) if isinstance(c, ft.Switch) and c.label.startswith("Detailed log"))
    assert switch.disabled and "Set by LOG_LEVEL=WARNING" in texts(view.control)


def test_open_logs_folder_opens_the_logs_dir(fake_page, services, monkeypatch):
    from bounty_board.ui.views.settings import place_system

    opened = []
    monkeypatch.setattr(place_system.os, "startfile", opened.append, raising=False)
    _button(_system(fake_page, services), "Open logs folder").on_click(None)
    assert opened == [services.log_dir]


def test_open_logs_folder_failure_shows_and_logs(fake_page, services, monkeypatch, caplog):
    from bounty_board.ui.views.settings import place_system

    def broken(path):
        raise OSError("no explorer")

    monkeypatch.setattr(place_system.os, "startfile", broken, raising=False)
    with caplog.at_level("ERROR", logger="bounty_board.ui.views.settings.place_system"):
        _button(_system(fake_page, services), "Open logs folder").on_click(None)
    shown = fake_page.show_dialog.call_args.args[0].content.value
    assert shown == "Could not open the folder: Windows refused it. The details are in the log."
    assert "no explorer" in caplog.text


def _save_diagnostics(fake_page, services, monkeypatch, answer):
    import asyncio

    from bounty_board.ui.views.settings import place_system

    SavePicker.answer, SavePicker.asked = answer, []
    monkeypatch.setattr(place_system.ft, "FilePicker", SavePicker)
    _button(_system(fake_page, services), "Save diagnostics…").on_click(None)
    task, *args = fake_page.run_task.call_args.args
    asyncio.run(task(*args))


def test_save_diagnostics_success_message(fake_page, services, monkeypatch, tmp_path):
    target = tmp_path / "diag"
    _save_diagnostics(fake_page, services, monkeypatch, str(target))
    assert SavePicker.asked[0]["allowed_extensions"] == ["zip"]
    assert SavePicker.asked[0]["file_name"].startswith("bounty_board-diagnostics-")
    assert (tmp_path / "diag.zip").exists()
    shown = fake_page.show_dialog.call_args.args[0].content.value
    assert shown == f"Diagnostics saved to {tmp_path / 'diag.zip'}"


def test_save_diagnostics_failure_shows_and_logs(fake_page, services, monkeypatch, tmp_path, caplog):
    with caplog.at_level("ERROR", logger="bounty_board.ui.views.settings.place_system"):
        _save_diagnostics(fake_page, services, monkeypatch, str(tmp_path / "missing" / "diag.zip"))
    assert fake_page.show_dialog.call_args.args[0].content.value.startswith("Could not save the diagnostics:")
    assert "saving the diagnostics" in caplog.text and caplog.records[-1].exc_info is not None


def test_cancelled_dialog_does_nothing(fake_page, services, monkeypatch, tmp_path):
    fake_page.show_dialog.reset_mock()
    _save_diagnostics(fake_page, services, monkeypatch, None)
    fake_page.show_dialog.assert_not_called()
    assert not list(tmp_path.glob("*.zip"))


def test_a_refresh_redraws_the_open_tab_unless_it_is_edited_in_place(fake_page, services, monkeypatch):
    shell = Shell(fake_page, services)
    shell.start()
    redrawn = []
    monkeypatch.setattr(shell._tabs[0][2], "refresh", lambda: redrawn.append("tournaments"))
    shell.refresh()
    assert redrawn == ["tournaments"]
    shell.rerender()  # rebuilds the open tab too, whatever it is
    assert redrawn == ["tournaments", "tournaments"]


def _record_run(uow, clock, **outcome):
    with uow() as u:
        run = u.runs.start(clock())
        u.runs.finish(run, RunOutcome(**outcome), clock())


@pytest.mark.parametrize(
    ("flag", "text"),
    [("checking_products", "Reading the product list…"), ("checking_stores", "Searching TCG+…")],
)
def test_the_header_says_which_background_read_is_running(fake_page, services, flag, text):
    shell = Shell(fake_page, services)
    setattr(services.scheduler, flag, True)
    shell.refresh_status()
    assert shell._status.value == text and shell._spinner.visible and not shell._check.disabled


def test_a_background_error_shows_in_the_header_in_the_warning_colour(fake_page, services):
    shell = Shell(fake_page, services)
    services.scheduler.last_error = "Couldn't reach TCG+."
    shell.refresh_status()
    assert shell._status.value == "Background error: Couldn't reach TCG+."
    assert shell._status.color == tk.color("danger")


def test_a_failed_last_check_shows_when_and_why(fake_page, services, uow, clock):
    _record_run(uow, clock, ok=False, error="down")
    shell = Shell(fake_page, services)
    shell.refresh_status()
    assert shell._status.value.startswith("Last check failed") and shell._status.value.endswith(": down")
    assert shell._status.color == tk.color("danger")


def test_the_last_check_counts_store_events_and_notes_pages_that_failed(fake_page, services, uow, clock):
    _record_run(uow, clock, ok=True, pages_found=2, regionals_found=3, store_events_found=4, error="one page")
    shell = Shell(fake_page, services)
    shell.refresh_status()
    assert shell._status.value.endswith("2 events · 3 tournaments · 4 store events · some pages failed")
    assert shell._status.color == tk.color("changed")


def test_copying_to_the_clipboard_sets_it_and_says_so(fake_page, monkeypatch):
    clipboard = MagicMock()
    clipboard.set = AsyncMock()
    monkeypatch.setattr(tk.ft, "Clipboard", lambda: clipboard)
    tk.copy_to_clipboard(fake_page, "ana@example.test", "Email")
    asyncio.run(fake_page.run_task.call_args.args[0]())
    clipboard.set.assert_awaited_once_with("ana@example.test")
    assert fake_page.show_dialog.called or fake_page.update.called
