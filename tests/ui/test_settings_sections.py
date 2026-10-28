#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 17:00:05.502576
Revised: 2026/10/28 10:35:15.872957

Settings sections' handlers: home by place name (typed, found, not found,
service down, cleared), start at logon refused by Windows, Telegram chat
detection and the secret fields when Credential Manager fails.
"""

import dataclasses
import logging
from types import SimpleNamespace

import flet as ft
import pytest

from bounty_board.application.notification_setup import NotificationSetup
from bounty_board.application.ports.geocoding import GeocodeError
from bounty_board.application.ports.notify import NotifyError
from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.ui.views.settings.channels import channels_section
from bounty_board.ui.views.settings.place_system import home_section, system_section
from tests.fakes import FakeChatFinder, FakeVault
from tests.ui.conftest import walk

pytestmark = pytest.mark.ui


@pytest.fixture(autouse=True)
def unmounted_fields(monkeypatch):
    """The fields aren't on a real page here, so their own ``update`` has nothing to send."""
    monkeypatch.setattr(ft.TextField, "update", lambda self: None)


def _shown(fake_page) -> str:
    return fake_page.show_dialog.call_args.args[0].content.value


def _field(control, label) -> ft.TextField:
    return next(c for c in walk(control) if isinstance(c, ft.TextField) and c.label == label)


def _button(control, text):
    return next(c for c in walk(control) if isinstance(c, ft.TextButton | ft.FilledTonalButton) and c.content == text)


# ------------------------------------------------------------- home


def _home(fake_page, services, **kwargs):
    section = home_section(fake_page, services, **kwargs)
    return section, _field(section, "Home (city, country)")


def test_setting_home_without_a_place_asks_for_one(fake_page, services, wired):
    section, field = _home(fake_page, services)
    field.value = "  "
    _button(section, "Set").on_click(None)
    assert field.error == "Type a place first" and wired.geocoder.queries == []


def test_a_found_place_becomes_home(fake_page, services, wired):
    wired.geocoder.places["Vigo, Spain"] = (42.24, -8.72)
    section, field = _home(fake_page, services)
    field.value = " Vigo, Spain "
    field.on_submit(None)
    home = services.settings.current.home
    assert (home.label, home.latitude, home.longitude) == ("Vigo, Spain", 42.24, -8.72)
    assert field.error is None and not _button(section, "Set").disabled
    assert not _button(section, "Clear").disabled


def test_a_place_not_found_says_so_and_keeps_home(fake_page, services, wired):
    section, field = _home(fake_page, services)
    field.value = "Atlantis"
    _button(section, "Set").on_click(None)
    assert field.error.startswith("Place not found") and not services.settings.current.home.is_set
    assert _button(section, "Clear").disabled


def test_the_location_service_down_says_why(fake_page, services, wired):
    wired.geocoder.error = GeocodeError("timed out")
    section, field = _home(fake_page, services)
    field.value = "Vigo, Spain"
    _button(section, "Set").on_click(None)
    assert field.error == (
        "The location service (OpenStreetMap) couldn't be reached. Check the connection and try again."
    )
    assert not _button(section, "Set").disabled  # usable again after a failure


def test_clearing_home(fake_page, services, wired):
    wired.geocoder.places["Vigo, Spain"] = (42.24, -8.72)
    services.geocoding.set_home("Vigo, Spain")
    section, field = _home(fake_page, services)
    assert field.value == "Vigo, Spain"
    _button(section, "Clear").on_click(None)
    assert not services.settings.current.home.is_set
    assert field.value == "" and _button(section, "Clear").disabled


def test_pick_on_map_only_when_the_map_can_be_opened(fake_page, services):
    picked = []
    section, _ = _home(fake_page, services, pick_on_map=lambda: picked.append(True))
    _button(section, "Pick on map").on_click(None)
    assert picked == [True]
    without, _ = _home(fake_page, services)
    assert not any(isinstance(c, ft.TextButton) and c.content == "Pick on map" for c in walk(without))


# ------------------------------------------------------------- start at logon


def test_start_at_logon_refused_by_windows_switches_back(fake_page, services, monkeypatch, caplog):
    def refuse(enabled):
        raise PermissionError("access denied")

    monkeypatch.setattr(services.start_at_logon, "set", refuse)
    switch = next(
        c for c in walk(system_section(fake_page, services)) if isinstance(c, ft.Switch) and "logon" in c.label
    )
    switch.value = True
    with caplog.at_level(logging.ERROR, "bounty_board.ui.views.settings.place_system"):
        switch.on_change(SimpleNamespace(control=switch))
    assert switch.value is False
    assert _shown(fake_page) == "Could not change start at logon: Windows didn't allow it (no permission there)."
    assert "changing start at logon failed" in caplog.text


def test_start_at_logon_switched_on(fake_page, services):
    switch = next(
        c for c in walk(system_section(fake_page, services)) if isinstance(c, ft.Switch) and "logon" in c.label
    )
    switch.value = True
    switch.on_change(SimpleNamespace(control=switch))
    assert services.settings.current.start_at_logon is True


# ------------------------------------------------------------- Telegram and secrets


class _BrokenVault(FakeVault):
    def get(self, name):
        raise SecretVaultError("locked")

    def set(self, name, value):
        raise SecretVaultError("locked")


def _channels(fake_page, services, wired, vault=None, finder=None):
    setup = NotificationSetup(wired.dispatcher, vault or FakeVault(), finder or FakeChatFinder("5"))
    return channels_section(fake_page, dataclasses.replace(services, notification_setup=setup))


def test_detecting_the_chat_fills_and_saves_it(fake_page, services, wired):
    section = _channels(fake_page, services, wired, finder=FakeChatFinder("4242"))
    _button(section, "Detect from last message").on_click(None)
    assert _field(section, "Chat ID").value == "4242"
    assert services.settings.current.telegram.chat_id == "4242"
    assert _shown(fake_page) == "Chat found and saved."


def test_detecting_with_no_messages_says_what_to_do(fake_page, services, wired):
    section = _channels(fake_page, services, wired, finder=FakeChatFinder(""))
    _button(section, "Detect from last message").on_click(None)
    assert _shown(fake_page) == "No messages found. Send your bot any message, then try again."
    assert services.settings.current.telegram.chat_id == ""


def test_detecting_with_telegram_down_says_why(fake_page, services, wired):
    refused = NotifyError("Telegram doesn't accept the bot token: check it in Settings → Telegram.")
    section = _channels(fake_page, services, wired, finder=FakeChatFinder(error=refused))
    _button(section, "Detect from last message").on_click(None)
    assert _shown(fake_page) == f"Couldn't find the chat: {refused}"


def test_a_typed_chat_id_is_saved_trimmed(fake_page, services, wired):
    field = _field(_channels(fake_page, services, wired), "Chat ID")
    field.value = " 77 "
    field.on_blur(None)
    assert services.settings.current.telegram.chat_id == "77"


def test_secret_fields_show_the_saved_secret_masked_and_save_a_new_one(fake_page, services, wired):
    vault = FakeVault()
    vault.set("telegram_token", "123:abc")
    section = _channels(fake_page, services, wired, vault=vault)
    token, password = _field(section, "Bot token"), _field(section, "App password")
    assert token.value == "123:abc" and token.password and token.can_reveal_password
    assert token.helper == "Saved in Windows Credential Manager"
    assert password.value == "" and password.hint_text == "Not saved yet" and password.helper is None
    token.on_blur(None)  # unchanged: nothing written back
    assert vault.values["telegram_token"] == "123:abc"
    password.value = " secret "
    password.on_submit(None)
    assert vault.values["smtp_password"] == "secret" and password.error is None


def test_secret_fields_when_credential_manager_fails(fake_page, services, wired):
    section = _channels(fake_page, services, wired, vault=_BrokenVault())
    token = _field(section, "Bot token")
    assert token.hint_text == "Windows Credential Manager can't be read right now. The details are in the log."
    token.value = "123:abc"
    token.on_submit(None)
    assert token.error == "Couldn't save it in Windows Credential Manager. The details are in the log."
