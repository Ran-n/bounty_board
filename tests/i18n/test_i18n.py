#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 10:03:58.021225
Revised: 2026/11/01 17:05:22.865590

The translation kernel: catalogs complete and consistent in every language,
plural rules, date patterns, language choice and the fallbacks.
"""

import datetime as dt
import logging
import string

import pytest

from bounty_board import i18n

OTHERS = sorted(set(i18n.LANGUAGES) - {i18n.DEFAULT})
SATURDAY = dt.datetime(2026, 10, 3, 9, 5)


def placeholders(text: str) -> set[str]:
    """Placeholder names; ``x_lower`` counts as ``x`` (a language may keep the original case)."""
    return {name.removesuffix("_lower") for _, name, _, _ in string.Formatter().parse(text) if name}


# ------------------------------------------------------------------ catalogs


@pytest.mark.parametrize("code", OTHERS)
def test_every_language_has_exactly_the_english_keys(code):
    english, other = i18n.keys("en"), i18n.keys(code)
    assert sorted(set(english) - set(other)) == [] and sorted(set(other) - set(english)) == []


@pytest.mark.parametrize("code", OTHERS)
def test_translations_only_use_placeholders_the_code_fills(code):
    english = i18n.keys("en")
    wrong = {
        key: placeholders(text) - placeholders(english[key])
        for key, text in i18n.keys(code).items()
        if placeholders(text) - placeholders(english[key]) - ({"count"} if key.endswith((".one", ".other")) else set())
    }
    assert wrong == {}


@pytest.mark.parametrize("code", OTHERS)
def test_translations_keep_every_value_but_the_count_of_a_singular(code):
    english = i18n.keys("en")
    dropped = {
        key: placeholders(english[key]) - placeholders(text)
        for key, text in i18n.keys(code).items()
        if not key.endswith(".one") and placeholders(english[key]) - placeholders(text)
    }
    assert dropped == {}


@pytest.mark.parametrize("code", sorted(i18n.LANGUAGES))
def test_every_text_fills_without_error(code, caplog):
    i18n.choose(code)
    for key, text in i18n.keys(code).items():
        values = {name: "x" for _, name, _, _ in string.Formatter().parse(text) if name}
        assert i18n.t(key, **values)
    assert not [r for r in caplog.records if r.levelno >= logging.ERROR]


@pytest.mark.parametrize("code", sorted(i18n.LANGUAGES))
def test_calendar_names_are_complete(code):
    i18n.choose(code)
    assert len(i18n.t("date.weekdays").split(",")) == len(i18n.t("date.weekdays_short").split(",")) == 7
    assert len(i18n.t("date.months").split(",")) == len(i18n.t("date.months_short").split(",")) == 12


@pytest.mark.parametrize("code", sorted(i18n.LANGUAGES))
def test_every_date_style_formats_a_moment(code):
    i18n.choose(code)
    styles = {k.split(".")[1] for k in i18n.keys(code) if k.startswith("date.") and "%" in i18n.keys(code)[k]}
    assert {"month", "month_year", "day_month", "stamp", "weekday_date_time", "weekday_long"} <= styles
    for style in styles:
        assert "%" not in i18n.format_date(SATURDAY, style)


# ---------------------------------------------------------------- choosing


@pytest.mark.parametrize(
    ("tag", "code"),
    [("es_ES", "es"), ("gl-ES", "gl"), ("ja", "ja"), ("de_AT.UTF-8", "de"), ("pt_BR", "en"), ("", "en"), (None, "en")],
)
def test_locale_tags_resolve_to_a_supported_language(tag, code):
    assert i18n.resolve(tag) == code


def test_system_choice_follows_the_configured_system_language():
    assert i18n.configure("fr_FR") == "fr"
    assert i18n.choose(i18n.SYSTEM) == "fr" and i18n.language() == "fr"
    assert i18n.choose("it") == "it" and i18n.system_language() == "fr"
    assert i18n.choose("xx") == "en"


def test_language_names_are_written_in_each_language():
    assert i18n.LANGUAGES["es"] == "Español" and i18n.LANGUAGES["ja"] == "日本語"


# --------------------------------------------------------------- lookups


def test_text_in_the_chosen_language_with_values():
    i18n.choose("es")
    assert i18n.t("tab.tournaments") == "Torneos"
    assert i18n.t("filter.within_km", km=100) == "A menos de 100 km"


@pytest.mark.parametrize(
    ("code", "count", "text"),
    [
        ("en", 1, "1 tournament"),
        ("en", 0, "0 tournaments"),
        ("es", 2, "2 torneos"),
        ("fr", 0, "0 tournoi"),
        ("fr", 1, "1 tournoi"),
        ("fr", 2, "2 tournois"),
        ("ja", 1, "1件の大会"),
    ],
)
def test_plural_forms_follow_each_language(code, count, text):
    i18n.choose(code)
    assert i18n.tn("count.tournaments", count) == text


def test_missing_key_is_logged_and_shown_as_itself(caplog):
    with caplog.at_level(logging.ERROR, logger="bounty_board.i18n"):
        assert i18n.t("no.such.key") == "no.such.key"
    assert "no.such.key" in caplog.text


def test_missing_plural_falls_back_to_the_key(caplog):
    with caplog.at_level(logging.ERROR, logger="bounty_board.i18n"):
        assert i18n.tn("no.such.plural", 2) == "no.such.plural.other"
    assert "no.such.plural.other" in caplog.text


def test_a_value_the_text_needs_but_did_not_get_is_logged(caplog):
    with caplog.at_level(logging.ERROR, logger="bounty_board.i18n"):
        assert i18n.t("filter.within_km", distance=5) == "Within {km} km"
    assert "filter.within_km" in caplog.text


def test_labels_translate_known_values_and_keep_unknown_ones():
    i18n.choose("de")
    assert i18n.label("region", "Europe") == "Europa"
    assert i18n.label("region", "Atlantis") == "Atlantis"


# ------------------------------------------------------------- formatting


@pytest.mark.parametrize(
    ("code", "style", "text"),
    [
        ("en", "weekday_date_time", "Sat 03 Oct 2026 09:05"),
        ("es", "weekday_long", "sábado 3 de octubre"),
        ("gl", "month_year", "outubro de 2026"),
        ("fr", "day_month", "3 oct."),
        ("de", "stamp", "3. Okt. 2026 09:05"),
        ("it", "weekday_day_month", "sab 03 ott"),
        ("ja", "weekday_date_time", "2026年10月3日(土) 09:05"),
    ],
)
def test_dates_follow_each_language(code, style, text):
    i18n.choose(code)
    assert i18n.format_date(SATURDAY, style) == text


def test_a_time_style_needs_a_time_of_day():
    with pytest.raises(ValueError, match="time of day"):
        i18n.format_date(dt.date(2026, 10, 3), "stamp")


def test_decimals_use_the_language_separator():
    assert i18n.decimal(1.25, 1) == "1.2"
    i18n.choose("es")
    assert i18n.decimal(1.26, 1) == "1,3"


def test_a_text_missing_from_the_chosen_language_falls_back_to_english(monkeypatch, caplog):
    catalogs = {"es": {}, "en": {"only.english": "English text"}}
    monkeypatch.setattr(i18n, "_catalog", catalogs.__getitem__)
    monkeypatch.setattr(i18n, "_current", "es")
    with caplog.at_level(logging.ERROR, logger="bounty_board.i18n"):
        assert i18n.t("only.english") == "English text"
    assert caplog.text == ""


def test_a_percent_sign_in_a_date_style_is_written_as_itself(monkeypatch):
    monkeypatch.setattr(i18n, "_catalog", lambda code: {"date.share": "%d%%"})
    assert i18n.format_date(dt.date(2026, 10, 5), "share") == "05%"


def test_a_missing_catalog_file_is_logged_and_empty(monkeypatch, tmp_path, caplog):
    (tmp_path / "locales").mkdir()
    monkeypatch.setattr(i18n.resources, "files", lambda package: tmp_path)
    with caplog.at_level(logging.ERROR, logger="bounty_board.i18n"):
        assert i18n._catalog.__wrapped__("xx") == {}
    assert "no translation catalog for 'xx'" in caplog.text


def test_a_catalog_that_is_not_json_is_logged_and_empty(monkeypatch, tmp_path, caplog):
    (tmp_path / "locales").mkdir()
    (tmp_path / "locales" / "xx.json").write_text("{broken", encoding="utf-8")
    monkeypatch.setattr(i18n.resources, "files", lambda package: tmp_path)
    with caplog.at_level(logging.ERROR, logger="bounty_board.i18n"):
        assert i18n._catalog.__wrapped__("xx") == {}
    assert "translation catalog 'xx' is not valid JSON" in caplog.text
