#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/28 09:29:56.189785
Revised: 2026/10/28 10:35:13.249587

What to tell the user when reading a source failed, in the language in use.
An exception's own text is for the log (URLs, HTTP internals, Python type
names, always in English); the user reads what kind of failure it was and
what to do:

- refused (``RefusedError``): the source's reason, already in words;
- signed out: the sign-in is no longer accepted;
- gone (``MissingError``, HTTP 404): removed from the source;
- a layout the app doesn't understand (``SiteLayoutError``): the site may
  have changed;
- any other ``SourceError``: the source couldn't be reached;
- the OS credential store failing (``SecretVaultError``);
- anything else is a bug in the app: the details are in the log.

``os_failure_text`` does the same for Windows refusing a file or folder:
no permission, not there, the disk full, or anything else.
"""

import errno
from enum import StrEnum

from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.ports.site import MissingError, RefusedError, SiteLayoutError, SourceError
from bounty_board.application.ports.store_entries import SignedOutError
from bounty_board.i18n import t


class Source(StrEnum):
    TCG_PLUS = "tcg_plus"
    OFFICIAL_SITE = "official_site"


def failure_text(error: BaseException, source: Source) -> str:
    """The failure in words for the user (see the module's docstring); never the exception's own text."""
    text = _text(error, t(f"failure.source.{source}"))
    return text[:1].upper() + text[1:]  # the source's name may open the sentence: "the One Piece site …"


DISK_FULL = {errno.ENOSPC}
DISK_FULL_WINDOWS = {39, 112}
"""``ERROR_HANDLE_DISK_FULL``, ``ERROR_DISK_FULL``."""


def os_failure_text(error: OSError) -> str:
    """Windows refusing a file or folder, in words for the user; never the error's own text."""
    if isinstance(error, PermissionError):
        return t("failure.os.denied")
    if isinstance(error, FileNotFoundError):
        return t("failure.os.not_found")
    if error.errno in DISK_FULL or getattr(error, "winerror", None) in DISK_FULL_WINDOWS:
        return t("failure.os.disk_full")
    return t("failure.os.other")


def _text(error: BaseException, name: str) -> str:
    if isinstance(error, RefusedError):
        return error.reason()
    if isinstance(error, SignedOutError):
        return t("failure.signed_out", source=name)
    if isinstance(error, MissingError):
        return t("failure.missing", source=name)
    if isinstance(error, SiteLayoutError):
        return t("failure.layout", source=name)
    if isinstance(error, SourceError):
        return t("failure.unreachable", source=name)
    if isinstance(error, SecretVaultError):
        return t("failure.vault")
    return t("failure.bug")
