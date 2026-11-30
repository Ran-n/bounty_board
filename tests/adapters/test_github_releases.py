#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/13 13:08:52.322932
Revised: 2026/11/23 08:01:44.757142

``GitHubReleases``: the latest release read from GitHub's API, its Windows zip, checksum and signature picked by
name, and every way the read can fail turned into a ``ReleaseFeedError`` with a readable text.
"""

import logging

import httpx
import pytest
import respx

from bounty_board.adapters.app_version import app_version
from bounty_board.adapters.github_releases import DEFAULT_URL, RELEASES_ENV, GitHubReleases, signature_name
from bounty_board.application.ports.site import SiteLayoutError
from bounty_board.application.ports.updates import ReleaseFeedError, ReleaseFeedLayoutError
from bounty_board.domain.updates import Version

URL = "https://api.test/repos/me/app/releases/latest"
DOWNLOAD = "https://github.com/Ran-n/bounty_board/releases/download/v0.17.0/"
FILES = ["bounty-board-0.17.0-windows.zip", "bounty-board-0.17.0-windows.zip.b3", "bounty-board-0.17.0-windows.zip.sig"]


def answer(tag: str = "v0.17.0", assets: list[str] | None = None) -> dict:
    """The fields of a real ``/releases/latest`` answer the app reads, plus some it doesn't."""
    names = FILES if assets is None else assets
    return {
        "tag_name": tag,
        "name": tag,
        "draft": False,
        "prerelease": False,
        "html_url": f"https://github.com/Ran-n/bounty_board/releases/tag/{tag}",
        "assets": [
            {"name": name, "browser_download_url": DOWNLOAD + name, "size": 98, "content_type": "application/zip"}
            for name in [*names, "bounty_board-0.17.0-py3-none-any.whl"]
        ],
    }


@pytest.fixture
def feed():
    with httpx.Client() as client:
        yield GitHubReleases(client, URL)


@respx.mock
def test_a_real_shaped_answer_gives_the_version_page_and_both_files(feed):
    respx.get(URL).respond(200, json=answer())
    release = feed.latest()
    assert release.version == Version(0, 17, 0)
    assert release.page_url == "https://github.com/Ran-n/bounty_board/releases/tag/v0.17.0"
    assert release.zip_url == DOWNLOAD + FILES[0]
    assert release.checksum_url == DOWNLOAD + FILES[1]
    assert release.signature_url == DOWNLOAD + FILES[2]
    assert release.installable


@respx.mock
def test_a_release_without_the_windows_zip_has_no_files(feed):
    respx.get(URL).respond(200, json=answer(assets=[]))
    release = feed.latest()
    assert release.zip_url is None and release.checksum_url is None and release.signature_url is None
    assert not release.installable


@respx.mock
def test_a_release_without_its_signature_is_listed_but_not_installable(feed):
    """A release nobody signed is never offered: the feed lists it, the checker says it has no build yet."""
    respx.get(URL).respond(200, json=answer(assets=FILES[:2]))
    release = feed.latest()
    assert release.signature_url is None and release.zip_url is not None and not release.installable


@respx.mock
def test_the_signature_is_the_zips_own_and_only_its_version_is_taken(feed):
    respx.get(URL).respond(200, json=answer(assets=["bounty-board-0.16.1-windows.zip.sig"]))
    release = feed.latest()
    assert release.zip_url is None and release.signature_url is None


@respx.mock
def test_assets_of_another_version_are_not_taken(feed):
    respx.get(URL).respond(200, json=answer(assets=["bounty-board-0.16.1-windows.zip"]))
    assert feed.latest().zip_url is None


def test_the_signature_asset_is_named_after_the_zip():
    assert signature_name("0.17.0") == "bounty-board-0.17.0-windows.zip.sig"


@respx.mock
def test_the_user_agent_and_accept_headers_are_sent(feed):
    route = respx.get(URL).respond(200, json=answer())
    feed.latest()
    sent = route.calls.last.request.headers
    assert sent["User-Agent"] == f"bounty_board/{app_version()}"
    assert sent["Accept"] == "application/vnd.github+json"


@respx.mock
@pytest.mark.parametrize(
    ("status", "words"),
    [(404, "HTTP 404 Not Found"), (403, "HTTP 403 Forbidden"), (500, "HTTP 500 Internal Server Error")],
    ids=["no releases yet", "rate limit", "server error"],
)
def test_an_http_error_is_a_feed_error_naming_the_status(feed, status, words):
    respx.get(URL).respond(status, json={"message": "API rate limit exceeded"})
    with pytest.raises(ReleaseFeedError) as raised:
        feed.latest()
    assert str(raised.value) == f"{URL}: {words}"
    assert not isinstance(raised.value, SiteLayoutError)


@respx.mock
def test_a_429_is_tried_again_then_reported(feed, pauses):
    route = respx.get(URL).respond(429, headers={"Retry-After": "2"})
    with pytest.raises(ReleaseFeedError, match="HTTP 429"):
        feed.latest()
    assert route.call_count == 3 and pauses == [2.0, 2.0]


@respx.mock
def test_a_503_then_200_succeeds(feed, pauses):
    respx.get(URL).mock(side_effect=[httpx.Response(503), httpx.Response(200, json=answer())])
    assert feed.latest().version == Version(0, 17, 0)
    assert len(pauses) == 1


@respx.mock
def test_being_offline_is_a_feed_error(feed):
    respx.get(URL).mock(side_effect=httpx.ConnectError("getaddrinfo failed"))
    with pytest.raises(ReleaseFeedError, match="ConnectError: getaddrinfo failed"):
        feed.latest()


@respx.mock
@pytest.mark.parametrize(
    "body",
    [b"<html>not json</html>", b'{"html_url": "x"}', b'{"tag_name": "v1.2", "html_url": "x"}', b"[]", b"null"],
    ids=["not json", "no tag", "tag v1.2", "a list", "null"],
)
def test_an_answer_the_app_doesnt_understand_is_a_layout_error(feed, body):
    respx.get(URL).respond(200, content=body)
    with pytest.raises(ReleaseFeedLayoutError, match="unexpected answer") as raised:
        feed.latest()
    assert isinstance(raised.value, SiteLayoutError) and str(raised.value).startswith(URL)


@respx.mock
def test_an_asset_without_a_name_is_a_layout_error(feed):
    respx.get(URL).respond(200, json={"tag_name": "v1.0.0", "html_url": "x", "assets": [{"size": 1}]})
    with pytest.raises(ReleaseFeedLayoutError):
        feed.latest()


def test_the_default_address_is_this_repos_latest_release():
    assert DEFAULT_URL == "https://api.github.com/repos/Ran-n/bounty_board/releases/latest"
    assert RELEASES_ENV == "BOUNTY_BOARD_RELEASES_URL"


@respx.mock
def test_a_query_in_the_address_stays_out_of_the_error(caplog):
    respx.get(URL + "?token=secret").respond(503)  # tried again, so the retry logs the address too
    with httpx.Client() as client, caplog.at_level(logging.INFO), pytest.raises(ReleaseFeedError) as raised:
        GitHubReleases(client, URL + "?token=secret").latest()
    ours = [r.getMessage() for r in caplog.records if r.name.startswith("bounty_board")]
    assert ours and "secret" not in str(raised.value) and not any("secret" in m for m in ours)
