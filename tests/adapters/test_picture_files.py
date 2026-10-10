#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:50:18.960517
Revised: 2026/10/09 18:29:37.616251

``HttpPictureFiles`` against mocked HTTP and a temporary folder.
"""

import logging

import httpx
import pytest
import respx
from blake3 import blake3

from bounty_board.adapters.picture_files import USER_AGENT, HttpPictureFiles
from bounty_board.application.ports.pictures import PictureError

URL = "https://img.test/prizes/Playmat.WEBP?v=2"


@pytest.fixture
def files(tmp_path):
    with httpx.Client() as client:
        yield HttpPictureFiles(tmp_path / "pictures", client)


@respx.mock
def test_download_saves_under_the_urls_blake3_name(files, tmp_path):
    route = respx.get(URL).respond(200, content=b"\x89img")
    assert not files.has(URL) and files.local_path(URL) is None
    files.download(URL)
    path = tmp_path / "pictures" / (blake3(URL.encode()).hexdigest() + ".webp")
    assert files.path_for(URL) == path and path.read_bytes() == b"\x89img"
    assert files.has(URL) and files.local_path(URL) == str(path.resolve())
    assert route.calls.last.request.headers["User-Agent"] == USER_AGENT
    assert not list(path.parent.glob("*.part"))


def test_url_without_a_usable_extension_gets_a_generic_one(files):
    assert files.path_for("https://img.test/picture").suffix == ".img"
    assert files.path_for("https://img.test/picture.toolongext").suffix == ".img"


@respx.mock
def test_http_failure_raises_and_saves_nothing(files):
    respx.get(URL).respond(404)
    with pytest.raises(PictureError):
        files.download(URL)
    assert not files.has(URL)


@respx.mock
def test_missing_picture_logs_one_line_with_the_status(files, caplog):
    respx.get(URL).respond(404)
    with pytest.raises(PictureError, match="HTTP 404 Not Found"):
        files.download(URL)
    (record,) = [r for r in caplog.records if r.name == "bounty_board.adapters.picture_files"]
    assert record.levelno == logging.WARNING
    assert record.getMessage() == f"prize picture {URL} unavailable: HTTP 404 Not Found"


@respx.mock
def test_network_error_raises(files):
    respx.get(URL).mock(side_effect=httpx.ConnectError("offline"))
    with pytest.raises(PictureError, match="offline"):
        files.download(URL)


@respx.mock
def test_unwritable_folder_raises(tmp_path):
    respx.get(URL).respond(200, content=b"img")
    blocker = tmp_path / "pictures"
    blocker.write_text("a file where the folder should be")
    with httpx.Client() as client, pytest.raises(PictureError):
        HttpPictureFiles(blocker, client).download(URL)


def test_a_half_written_copy_is_not_a_saved_picture(files):
    path = files.path_for(URL)
    path.parent.mkdir(parents=True)
    path.with_name(path.name + ".part").write_bytes(b"im")
    assert files.local_path(URL) is None and not files.has(URL)


@respx.mock
def test_the_kind_of_picture_is_named_in_the_log(tmp_path, caplog):
    respx.get(URL).respond(404)
    with httpx.Client() as client:
        files = HttpPictureFiles(tmp_path / "products", client, kind="product picture")
        with pytest.raises(PictureError):
            files.download(URL)
    assert caplog.records[-1].getMessage() == f"product picture {URL} unavailable: HTTP 404 Not Found"
