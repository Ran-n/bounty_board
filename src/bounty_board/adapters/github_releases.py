#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:51.503166
Revised: 2026/11/15 00:17:34.453182

The app's latest release, read from GitHub's releases API (``/releases/latest`` already leaves out drafts and
pre-releases). GitLab and Codeberg carry the same releases, so one source is enough. GitHub refuses requests
without a User-Agent and allows 60 unauthenticated calls an hour per address, far more than one check a day.
"""

import logging

import httpx

from bounty_board.adapters import http_retry
from bounty_board.adapters.app_version import app_version
from bounty_board.adapters.http_errors import one_line, safe_url
from bounty_board.application.ports.updates import ReleaseFeedError, ReleaseFeedLayoutError
from bounty_board.domain.updates import Release, parse_version

logger = logging.getLogger("bounty_board.adapters.github_releases")

DEFAULT_URL = "https://api.github.com/repos/Ran-n/bounty_board/releases/latest"
RELEASES_ENV = "BOUNTY_BOARD_RELEASES_URL"
"""Replaces ``DEFAULT_URL`` (tests and the packaged-build check serve a release of their own)."""
TIMEOUT_S = 20.0


def zip_name(version: str) -> str:
    """The Windows zip's asset name (``scripts/build_windows.py``)."""
    return f"bounty-board-{version}-windows.zip"


def checksum_name(version: str) -> str:
    return zip_name(version) + ".b3"


def signature_name(version: str) -> str:
    """The signature of the zip's checksum (``.sig``, ``scripts/build_windows.py``): what proves who made the zip."""
    return zip_name(version) + ".sig"


class GitHubReleases:
    def __init__(self, client: httpx.Client, url: str = DEFAULT_URL) -> None:
        self._client = client
        self._url = url
        self._headers = {"Accept": "application/vnd.github+json", "User-Agent": f"bounty_board/{app_version()}"}

    def latest(self) -> Release:
        where = safe_url(self._url)
        try:
            response = http_retry.send(self._client, "GET", self._url, headers=self._headers, timeout=TIMEOUT_S)
            response.raise_for_status()
        except httpx.HTTPError as ex:
            raise ReleaseFeedError(f"{where}: {one_line(ex)}") from ex
        try:
            body = response.json()
            version = parse_version(str(body["tag_name"]))
            page = str(body["html_url"])
            assets = {
                str(a["name"]): str(a["browser_download_url"]) for a in body.get("assets") or [] if isinstance(a, dict)
            }
        except (ValueError, KeyError, TypeError, AttributeError) as ex:
            raise ReleaseFeedLayoutError(f"{where}: unexpected answer ({type(ex).__name__}: {ex})") from ex
        release = Release(
            version,
            page,
            assets.get(zip_name(str(version))),
            assets.get(checksum_name(str(version))),
            assets.get(signature_name(str(version))),
        )
        logger.debug("latest release %s (zip: %s)", version, release.zip_url is not None)
        return release
