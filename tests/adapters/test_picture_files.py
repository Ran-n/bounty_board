#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:50:18.960517
Revised: 2026/10/07 14:44:37.067318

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
    assert not files.has(URL) and files.read(URL) is None
    files.download(URL)
    path = tmp_path / "pictures" / (blake3(URL.encode()).hexdigest() + ".webp")
    assert files.path_for(URL) == path and path.read_bytes() == b"\x89img"
    assert files.has(URL) and files.read(URL) == b"\x89img"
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


def test_unreadable_copy_reads_as_missing(files, monkeypatch):
    path = files.path_for(URL)
    path.parent.mkdir(parents=True)
    path.write_bytes(b"img")

    def broken(self):
        raise OSError("locked")

    monkeypatch.setattr(type(path), "read_bytes", broken)
    assert files.read(URL) is None
