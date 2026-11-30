#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 10:03:58.089341
Revised: 2026/11/15 00:18:24.478944

The app in another language: alerts, store event history, labels built by
the application, and the saved choice (the window itself: tests/ui/test_language.py).
"""

import datetime as dt
import json
import locale
import sys
from types import SimpleNamespace
from zoneinfo import ZoneInfo

import pytest

from bounty_board import i18n
from bounty_board.adapters import system_locale
from bounty_board.adapters.settings_json import JsonSettingsRepository
from bounty_board.application.board_filters import undated_label
from bounty_board.bootstrap import container
from bounty_board.domain import alerts
from bounty_board.domain.events import FieldChange
from bounty_board.domain.players import field_error, player_field_label
from bounty_board.domain.pricing import Money
from bounty_board.domain.store_events import STORE_EVENT_FIELDS, StoreEvent, fee_text, shown_value
from bounty_board.ui import formatting
from bounty_board.ui.views.stores import kind_label
from tests.fakes import regional

MADRID = ZoneInfo("Europe/Madrid")


def store_event(**changes) -> StoreEvent:
    values = dict(
        id=7,
        store_id=3,
        store_name="Dragon Store",
        series="Store Tournament",
        starts_at=dt.datetime(2026, 10, 10, 17, 0, tzinfo=MADRID),
        address="Rúa do Príncipe 1, Vigo",
        coordinates=None,
        entry_fee=Money(500, "EUR"),
        capacity=16,
        lottery=True,
        registration_opens_at=None,
    )
    values.update(changes)
    return StoreEvent(**values)


# ------------------------------------------------------------------ domain


def test_alerts_are_written_in_the_language_in_use():
    i18n.choose("es")
    alert = alerts.new_regional(1, regional(), "Regional")
    assert alert.headline.startswith("NUEVO REGIONAL:") and "Sede: " in alert.detail
    assert alerts.reminder(1, regional(), 0).headline.startswith("PRONTO (HOY)")


def test_store_alert_dates_and_places_in_the_language_in_use():
    i18n.choose("de")
    detail = alerts.new_store_event(store_event()).detail
    assert "Wann: Sa. 10. Okt. 2026 17:00" in detail and "Plätze: 16 (Verlosung)" in detail


def test_summary_plural_in_another_language():
    i18n.choose("fr")
    assert alerts.summary([], []).headline == "Suivi de 0 événement, 0 tournoi à venir"


def test_store_event_stored_values_do_not_depend_on_the_language():
    event = store_event(lottery=False, entry_fee=Money(0, "EUR"))
    english = {name: shown(event) for name, shown in STORE_EVENT_FIELDS.items()}
    i18n.choose("ja")
    assert {name: shown(event) for name, shown in STORE_EVENT_FIELDS.items()} == english
    assert english["starts_at"] == "Sat 10 Oct 2026 17:00" and english["entry_fee"] == "Free"


@pytest.mark.parametrize(
    ("field", "stored", "shown"),
    [
        ("starts_at", "Sat 10 Oct 2026 17:00", "sáb 10 oct 2026 17:00"),
        ("lottery", "yes", "sí"),
        ("cancelled", "no", "no"),
        ("entry_fee", "Free", "Gratis"),
        ("entry_fee", "€5", "€5"),
        ("address", "yes", "yes"),
        ("starts_at", "not a date", "not a date"),
        ("starts_at", "Mon 10 Oct 2026 17:00", "Mon 10 Oct 2026 17:00"),
    ],
)
def test_stored_values_are_shown_in_the_language_in_use(field, stored, shown):
    i18n.choose("es")
    assert shown_value(field, stored) == shown


def test_change_lines_translate_field_and_stored_values():
    i18n.choose("es")
    line = alerts.change_line(FieldChange("lottery", "no", "yes"))
    assert line == "Sorteo: no → sí"
    assert alerts.change_line(FieldChange("venue", "", "Vigo")) == "Sede: (vacío) → Vigo"


def test_free_entry_fee_in_the_language_in_use():
    i18n.choose("it")
    assert fee_text(Money(0, "EUR")) == "Gratis" and fee_text(None) == ""


def test_player_labels_and_errors_in_the_language_in_use():
    i18n.choose("gl")
    assert player_field_label("birth_date") == "Data de nacemento"
    assert field_error("email", "nope", dt.date(2026, 1, 1)) == "Escribe un correo como nome@exemplo.com"


# ------------------------------------------------------------- application


def test_undated_group_label_in_the_language_in_use():
    i18n.choose("es")
    assert undated_label() == "Fecha por confirmar"


# ---------------------------------------------------------------------- ui


def test_formatting_in_the_language_in_use():
    i18n.choose("es")
    now = dt.datetime(2026, 10, 4, 12, 0, tzinfo=dt.UTC)
    assert formatting.countdown(0) == "HOY" and formatting.countdown(3) == "en 3 d"
    assert formatting.relative_time(now - dt.timedelta(minutes=5), now) == "hace 5 min"
    assert formatting.distance_label(2.5) == "2,5 km"


def test_store_event_kinds_keep_official_names_and_translate_other():
    i18n.choose("es")
    assert kind_label("Store Championship") == "Store Championship" and kind_label("Other") == "Otro"


# -------------------------------------------------------- persisted choice


def test_the_language_is_saved_and_applied_on_every_change(tmp_path, monkeypatch):
    monkeypatch.setattr(container, "system_locale_tag", lambda: "es_ES")
    path = tmp_path / "settings.json"
    repo = JsonSettingsRepository(path)
    container._follow_language(repo)
    assert i18n.language() == "es"
    repo.update(lambda s: setattr(s, "language", "de"))
    assert i18n.language() == "de"
    assert repo.flush()  # the file is written in the background: wait for it before the next start reads it
    assert json.loads(path.read_text(encoding="utf-8"))["language"] == "de"
    container._follow_language(JsonSettingsRepository(path))  # the next start
    assert i18n.language() == "de"
    repo.update(lambda s: setattr(s, "language", i18n.SYSTEM))
    assert i18n.language() == "es"
    repo.close()


def test_a_reset_settings_file_is_reported_in_the_language_in_use(tmp_path):
    path = tmp_path / "settings.json"
    path.write_text("{broken", encoding="utf-8")
    repo = JsonSettingsRepository(path)
    i18n.choose("es")
    assert (
        repo.load_error.startswith("El archivo de ajustes no se podía leer") and "settings.json.bad" in repo.load_error
    )


# ----------------------------------------------------------- system locale


def test_system_locale_from_the_process_locale_off_windows(monkeypatch):
    monkeypatch.setattr(sys, "platform", "linux")
    monkeypatch.setattr(locale, "getlocale", lambda: ("it_IT", "UTF-8"))
    assert system_locale.system_locale_tag() == "it_IT"


def test_system_locale_from_the_environment_last(monkeypatch):
    monkeypatch.setattr(sys, "platform", "linux")
    monkeypatch.setattr(locale, "getlocale", lambda: (None, None))
    for name in ("LC_ALL", "LC_MESSAGES"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("LANG", "fr_FR.UTF-8")
    assert system_locale.system_locale_tag() == "fr_FR.UTF-8"


def test_unknown_system_locale_is_logged(monkeypatch, caplog):
    monkeypatch.setattr(sys, "platform", "linux")
    monkeypatch.setattr(locale, "getlocale", lambda: (None, None))
    for name in ("LC_ALL", "LC_MESSAGES", "LANG"):
        monkeypatch.delenv(name, raising=False)
    assert system_locale.system_locale_tag() == ""
    assert "system language unknown" in caplog.text


def _windows_language(monkeypatch, read):
    monkeypatch.setattr(sys, "platform", "win32")
    monkeypatch.setattr(locale, "getlocale", lambda: (None, None))
    for name in ("LC_ALL", "LC_MESSAGES", "LANG"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setattr(system_locale, "ctypes", SimpleNamespace(windll=SimpleNamespace(kernel32=read)))


def test_system_locale_from_the_windows_display_language(monkeypatch):
    kernel = SimpleNamespace(GetUserDefaultUILanguage=lambda: 0x0C0A)  # Spanish (Spain)
    _windows_language(monkeypatch, kernel)
    assert system_locale.system_locale_tag() == "es_ES"


def test_an_unreadable_windows_display_language_falls_back_to_the_environment(monkeypatch, caplog):
    def broken():
        raise OSError("no kernel")

    _windows_language(monkeypatch, SimpleNamespace(GetUserDefaultUILanguage=broken))
    monkeypatch.setenv("LANG", "gl_ES")
    assert system_locale.system_locale_tag() == "gl_ES"
    assert "could not read the Windows display language" in caplog.text


def test_an_unknown_windows_language_id_is_logged_and_falls_back(monkeypatch, caplog):
    _windows_language(monkeypatch, SimpleNamespace(GetUserDefaultUILanguage=lambda: 0xFFFF))
    assert system_locale.system_locale_tag() == ""
    assert "unknown Windows display language id 0xffff" in caplog.text


@pytest.mark.skipif(sys.platform != "win32", reason="Windows display language")
def test_windows_display_language_is_a_known_tag():
    assert i18n.resolve(system_locale.system_locale_tag()) in i18n.LANGUAGES
