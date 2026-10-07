#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 10:03:58.158756
Revised: 2026/10/07 14:42:30.860771

The window in another language: built in it, rebuilt in place when the
language changes, and the Appearance language picker.
"""

from types import SimpleNamespace

import flet as ft
import pytest

from bounty_board import i18n
from bounty_board.ui.app import DesktopApp
from bounty_board.ui.flags import flag
from bounty_board.ui.shell import Shell
from bounty_board.ui.views.settings.appearance import SYSTEM_KEY, language_picker
from tests.ui.conftest import texts, walk

pytestmark = pytest.mark.ui


def test_the_window_is_built_in_the_language_in_use(fake_page, services):
    i18n.choose("ja")
    shell = Shell(fake_page, services)
    shell.start()
    labels = [d.label for d in shell._rail.destinations]
    assert labels[0] == "大会" and labels[-1] == "設定"
    assert "今すぐ確認" in [c.content for c in walk(shell.control) if isinstance(c, ft.FilledButton)]


def test_language_picker_saves_the_choice_and_system_again(services):
    i18n.configure("gl_ES")
    picker = language_picker(services)
    assert picker.value == SYSTEM_KEY and picker.options[0].text == "System (Galego)"
    assert [o.key for o in picker.options[1:]] == list(i18n.LANGUAGES)
    picker.on_select(SimpleNamespace(control=SimpleNamespace(value="fr")))
    assert services.settings.current.language == "fr"
    assert language_picker(services).value == "fr"
    picker.on_select(SimpleNamespace(control=SimpleNamespace(value=SYSTEM_KEY)))
    assert services.settings.current.language == i18n.SYSTEM


@pytest.mark.parametrize("code", sorted(i18n.LANGUAGES))
def test_every_language_has_a_bundled_flag(code):
    assert flag(i18n.FLAGS[code]) is not None


def _flag_png(control: ft.Control) -> bytes:
    return next(c.src for c in walk(control) if isinstance(c, ft.Image))


def test_language_picker_shows_each_language_flag(services):
    i18n.configure("gl_ES")
    picker = language_picker(services)
    assert _flag_png(picker.leading_icon) == flag("es-ga")  # System: the flag of the language it gives
    assert [_flag_png(o.leading_icon) for o in picker.options] == [
        flag(i18n.FLAGS[code]) for code in ["gl", *i18n.LANGUAGES]
    ]
    services.settings.update(lambda s: setattr(s, "language", "ja"))
    assert _flag_png(language_picker(services).leading_icon) == flag("jp")


def test_a_language_change_rebuilds_the_window_in_place(fake_page, services):
    fake_page.controls = []
    app = DesktopApp(services, start_hidden=False)
    app._page, app._theme_id, app._language = fake_page, services.settings.current.theme, "en"
    app._shell = Shell(fake_page, services)
    i18n.choose("it")
    app._on_settings_change(services.settings.current)
    assert app._language == "it" and fake_page.controls == [app._shell.control]
    assert "Tornei" in [d.label for d in app._shell._rail.destinations]
    assert fake_page.locale_configuration.current_locale == ft.Locale("it")
    assert "Non ancora controllato" in texts(app._shell.control)


def test_an_unrelated_settings_change_does_not_rebuild_the_window(fake_page, services):
    app = DesktopApp(services, start_hidden=False)
    app._page, app._theme_id, app._language = fake_page, services.settings.current.theme, "en"
    shell = app._shell = Shell(fake_page, services)
    app._on_settings_change(services.settings.current)
    assert app._shell is shell
