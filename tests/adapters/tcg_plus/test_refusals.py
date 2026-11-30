#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/28 09:29:56.316830
Revised: 2026/11/15 00:18:06.507624

TCG+ refusal codes in words: the app's own texts, TCG+'s catalog in the
language in use or in English, and never a bare code; plus the script that
refreshes TCG+'s catalog from its website.
"""

import importlib.util
import json
import logging
from pathlib import Path

import pytest
import respx

from bounty_board import i18n
from bounty_board.adapters.tcg_plus import refusals

SCRIPT = Path(__file__).resolve().parents[3] / "scripts" / "tcg_plus_messages.py"


@pytest.fixture
def script():
    spec = importlib.util.spec_from_file_location("tcg_plus_messages", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.mark.parametrize("code", refusals.TCG_PLUS_LANGUAGES)
def test_tcg_plus_catalogs_ship_with_the_app(code):
    catalog = refusals._catalog(code)
    assert len(catalog) > 1000 and catalog["EVEventAppliedUser002"]


def test_every_code_the_app_handles_is_one_tcg_plus_has():
    known = set(refusals._catalog("en")) | set(refusals._catalog("ja"))
    assert set(refusals.OUTCOMES) | set(refusals.OWN) <= known


@pytest.mark.parametrize("name", sorted(set(refusals.OWN.values()) | {"unknown", "status"}))
def test_the_apps_own_texts_exist(name):
    assert f"tcg_plus_refusal.{name}" in i18n.keys("en")


def test_no_code_has_both_an_outcome_and_a_text():
    assert not set(refusals.OUTCOMES) & set(refusals.OWN)


@pytest.mark.parametrize(
    ("language", "text"),
    [
        ("en", "The capacity must be 8 or less."),
        ("fr", "La capacité doit être inférieure ou égale à 8."),
        (
            "es",
            "TCG+ lo ha rechazado por un motivo para el que la aplicación aún no tiene texto",
        ),  # TCG+'s is half English
        ("gl", "TCG+ rexeitouno por un motivo para o que a aplicación aínda non ten texto"),  # TCG+ has no Galician
    ],
)
def test_tcg_plus_texts_show_only_in_the_language_in_use(language, text):
    i18n.choose(language)
    assert refusals.describe("EVEventClass021", {"max": 8}).startswith(text)


def test_a_text_tcg_plus_has_only_in_english_is_logged_not_shown(caplog):
    i18n.choose("de")
    with caplog.at_level(logging.WARNING, logger="bounty_board.adapters.tcg_plus.refusals"):
        text = refusals.describe("EVEventClass021", {"max": 8})
    assert text.endswith("(TCG+-Code EVEventClass021).") and "capacity" not in text
    assert "no de text (TCG+: 'The capacity must be %s or less.')" in caplog.text


def test_the_apps_own_texts_follow_the_language_in_use():
    i18n.choose("gl")
    assert refusals.describe("ECEventApply011") == "O evento está completo."


def test_an_unknown_code_is_named_never_shown_bare(caplog):
    with caplog.at_level(logging.WARNING, logger="bounty_board.adapters.tcg_plus.refusals"):
        text = refusals.describe("EVSomethingNew001")
    assert text == "TCG+ gave a reason the app doesn't know yet (TCG+ code EVSomethingNew001)."
    assert "'EVSomethingNew001' has no text" in caplog.text


def test_only_the_first_outcome_counts():
    codes = ["brandNew", "EVEventAppliedUser002", "EVEventAppliedUser001"]
    assert refusals.outcome(codes) is refusals.OUTCOMES["EVEventAppliedUser002"]
    assert refusals.outcome(["brandNew"]) is None


def test_an_unreadable_catalog_is_logged_and_read_as_empty(monkeypatch, tmp_path, caplog):
    (tmp_path / "messages").mkdir()
    (tmp_path / "messages" / "en.json").write_text("{not json", encoding="utf-8")
    monkeypatch.setattr(refusals.resources, "files", lambda _: tmp_path)
    refusals._catalog.cache_clear()
    try:
        with caplog.at_level(logging.ERROR, logger="bounty_board.adapters.tcg_plus.refusals"):
            assert refusals._catalog("en") == {}
        assert "catalog 'en' unreadable" in caplog.text
    finally:
        refusals._catalog.cache_clear()


def test_the_script_reads_flat_catalogs_and_skips_nested_ones(script):
    text = 'x={AlertMessage:{B:"two \\"q\\"",A:" it\\\'s ",E:""},y:{AlertMessage:{n:{a:"b"}}}}'
    starts = [i + len("AlertMessage:{") for i in range(len(text)) if text.startswith("AlertMessage:{", i)]
    assert script._catalog(text, starts[0]) == {"A": "it's", "B": 'two "q"'}
    assert script._catalog(text, starts[1]) == {}


def test_the_shipped_catalogs_are_what_the_script_writes():
    for code in refusals.TCG_PLUS_LANGUAGES:
        path = Path(refusals.__file__).parent / "messages" / f"{code}.json"
        catalog = json.loads(path.read_text(encoding="utf-8"))
        assert path.read_text(encoding="utf-8") == json.dumps(catalog, ensure_ascii=False, indent=1) + "\n"
        assert list(catalog) == sorted(catalog) and all(catalog.values())


@pytest.mark.live
def test_the_shipped_catalogs_match_the_live_site(script, tmp_path):
    """Fails when TCG+ changed its messages: run ``uv run python scripts/tcg_plus_messages.py`` and review the diff."""
    assert script.refresh(tmp_path) == 0
    for code in refusals.TCG_PLUS_LANGUAGES:
        shipped = Path(refusals.__file__).parent / "messages" / f"{code}.json"
        assert (tmp_path / f"{code}.json").read_text(encoding="utf-8") == shipped.read_text(encoding="utf-8"), code


@pytest.mark.parametrize("language", sorted(i18n.LANGUAGES))
def test_every_code_with_the_apps_words_reads_in_every_language(language, caplog):
    i18n.choose(language)
    for code, name in refusals.OWN.items():
        assert refusals.describe(code) == i18n.t(f"tcg_plus_refusal.{name}") and "{" not in refusals.describe(code)
    assert "translation" not in caplog.text


@pytest.mark.parametrize(
    ("text", "said"),
    [
        ('AlertMessage:{A:"one",B:"two"', "never closes"),
        ('AlertMessage:{A:"one', "never closes"),
        ('AlertMessage:{A:"bad \\x escape"}', "JSON can't read"),
    ],
)
def test_a_catalog_the_script_cannot_read_is_named_not_a_traceback(script, caplog, text, said):
    """A changed site script ended the refresh with an IndexError, AttributeError or JSONDecodeError."""
    with caplog.at_level("ERROR", logger="tcg_plus_messages"):
        assert script._catalog(text, len("AlertMessage:{")) == {}
    assert said in caplog.text


@respx.mock
def test_a_site_that_cannot_be_reached_ends_the_refresh_with_a_reason(script, tmp_path, caplog):
    respx.get(script.SITE).respond(503)
    with caplog.at_level("ERROR", logger="tcg_plus_messages"):
        assert script.refresh(tmp_path) == 1
    assert "could not read" in caplog.text and not list(tmp_path.iterdir())
