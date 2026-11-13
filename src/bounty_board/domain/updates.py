#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:51.980550
Revised: 2026/11/13 14:04:27.156133

New versions of the app: a release's version number, compared as numbers (``0.10.0`` is newer than ``0.9.0``),
and which release, if any, is worth offering to the user.
"""

import re
from dataclasses import dataclass

VERSION = re.compile(r"v?([0-9]+)\.([0-9]+)\.([0-9]+)")
"""``v0.15.0`` or ``0.15.0``: a release tag, or the running version; nothing before or after (no ``-rc1``)."""


@dataclass(frozen=True, slots=True, order=True)
class Version:
    major: int
    minor: int
    patch: int

    def __str__(self) -> str:
        return f"{self.major}.{self.minor}.{self.patch}"


def parse_version(text: str) -> Version:
    """``Version`` from ``v1.2.3`` or ``1.2.3``; ``ValueError`` on anything else (``unknown``, ``1.2``,
    ``v1.2.3-rc1``)."""
    match = VERSION.fullmatch(text.strip())
    if match is None:
        raise ValueError(f"not a version number: {text!r}")
    return Version(*(int(part) for part in match.groups()))


def version_or_none(text: str) -> Version | None:
    """``parse_version``, with ``None`` for text that isn't a version (an unknown running version, no skipped one)."""
    try:
        return parse_version(text)
    except ValueError:
        return None


@dataclass(frozen=True, slots=True)
class Release:
    """A published release: its page (the release notes) and, when it has them, the Windows zip and its checksum."""

    version: Version
    page_url: str
    zip_url: str | None = None
    checksum_url: str | None = None

    @property
    def installable(self) -> bool:
        """Whether it carries what an install needs: the zip and its BLAKE3 file."""
        return self.zip_url is not None and self.checksum_url is not None


def update_to_offer(current: Version | None, latest: Release, skipped: str) -> Release | None:
    """``latest`` when it is newer than the running version (always, when that is unknown) and than the version
    the user skipped; else ``None``."""
    if current is not None and latest.version <= current:
        return None
    passed = version_or_none(skipped)
    if passed is not None and latest.version <= passed:
        return None
    return latest
