#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/28 09:29:56.461292
Revised: 2026/11/01 17:05:21.103134

failure_text: every kind of failure reading a source in words for the user,
in every language, and never the exception's own text.
"""

import pytest

from bounty_board import i18n
from bounty_board.application.failures import Source, failure_text, os_failure_text, unexpected_failure_text
from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.ports.site import MissingError, RefusedError, SiteLayoutError, SourceError
from bounty_board.application.ports.store_entries import SignedOutError
from bounty_board.i18n import t

RAW = "https://internal.test/api: HTTP 503 KeyError 'x'"
ERRORS = [
    SourceError(RAW),
    SiteLayoutError(RAW),
    MissingError(RAW),
    SignedOutError(RAW),
    SecretVaultError(RAW),
    KeyError(RAW),
    ZeroDivisionError(RAW),
]


class _Refused(RefusedError):
    def reason(self) -> str:
        return "The event is full."


@pytest.mark.parametrize(
    ("error", "source", "text"),
    [
        (SourceError(RAW), Source.TCG_PLUS, "Couldn't reach TCG+. Check the internet connection"),
        (SourceError(RAW), Source.OFFICIAL_SITE, "Couldn't reach the One Piece site."),
        (SiteLayoutError(RAW), Source.OFFICIAL_SITE, "The One Piece site sent an answer the app doesn't understand"),
        (MissingError(RAW), Source.TCG_PLUS, "TCG+ no longer has this page: it may have been removed."),
        (SignedOutError(RAW), Source.TCG_PLUS, "TCG+ no longer accepts the sign-in."),
        (SecretVaultError(RAW), Source.TCG_PLUS, "Windows Credential Manager couldn't be read or written."),
        (KeyError(RAW), Source.TCG_PLUS, "Something went wrong inside the app. The details are in the log."),
        (_Refused(RAW), Source.TCG_PLUS, "The event is full."),
    ],
)
def test_each_kind_of_failure_reads_as_what_happened(error, source, text):
    assert failure_text(error, source).startswith(text)


@pytest.mark.parametrize("code", sorted(i18n.LANGUAGES))
@pytest.mark.parametrize("source", list(Source))
@pytest.mark.parametrize("error", ERRORS, ids=lambda e: type(e).__name__)
def test_no_language_shows_the_raw_error_or_a_placeholder(code, source, error, caplog):
    i18n.choose(code)
    text = failure_text(error, source)
    assert RAW not in text and "{" not in text and text[:1] == text[:1].upper()
    assert "translation" not in caplog.text  # every key exists and fills


def test_a_name_opening_the_sentence_is_capitalised():
    i18n.choose("es")
    assert failure_text(SiteLayoutError(RAW), Source.OFFICIAL_SITE).startswith("La web de One Piece ha enviado")


@pytest.mark.parametrize(
    ("error", "text"),
    [
        (PermissionError(13, "Access is denied"), "Windows didn't allow it (no permission there)."),
        (FileNotFoundError(2, "No such file"), "The file or folder isn't there any more."),
        (OSError(28, "No space left on device"), "The disk is full."),
        (OSError(22, "Invalid argument"), "Windows refused it. The details are in the log."),
    ],
)
def test_windows_refusing_a_file_says_why(error, text):
    assert os_failure_text(error) == text


def test_a_full_disk_is_told_by_its_windows_code_too():
    error = OSError(0, "There is not enough space on the disk")
    error.winerror = 112
    assert os_failure_text(error) == "The disk is full."


@pytest.mark.parametrize("code", sorted(i18n.LANGUAGES))
@pytest.mark.parametrize("error", [PermissionError(RAW), FileNotFoundError(RAW), OSError(28, RAW), OSError(RAW)])
def test_no_language_shows_the_raw_os_error(code, error, caplog):
    i18n.choose(code)
    text = os_failure_text(error)
    assert RAW not in text and "{" not in text and "translation" not in caplog.text


def test_a_failure_no_source_explains_is_the_vault_or_a_bug():
    assert unexpected_failure_text(SecretVaultError("locked")) == t("failure.vault")
    assert unexpected_failure_text(RuntimeError("x")) == t("failure.bug")
    assert unexpected_failure_text(SourceError("down")) == t("failure.bug")  # a source's failure needs its source


def test_a_refusal_without_wording_of_its_own_gives_its_message_as_the_reason():
    assert RefusedError("The event is full.").reason() == "The event is full."
