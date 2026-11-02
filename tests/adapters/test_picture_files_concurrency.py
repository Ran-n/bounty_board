#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:22.126365
Revised: 2026/11/02 08:41:13.287769

``HttpPictureFiles``: private temp files, and the overall download deadline.
"""

import io
import time
from pathlib import Path

import httpx
import pytest
import respx
from PIL import Image

from bounty_board.adapters import picture_files
from bounty_board.adapters.picture_files import HttpPictureFiles
from bounty_board.application.ports.pictures import PictureError

URL = "https://img.test/prizes/Playmat.webp"


def _png() -> bytes:
    out = io.BytesIO()
    Image.new("RGB", (4, 3), "red").save(out, format="PNG")
    return out.getvalue()


PNG = _png()


@pytest.mark.regression
@respx.mock
def test_downloads_of_one_url_do_not_share_a_temp_file(tmp_path, monkeypatch):
    """Both threads wrote <hash>.part: one's replace() could take the other's half-written bytes or fail."""
    respx.get(URL).respond(200, content=PNG)
    seen = []
    real = Path.replace

    def spy(self, target):
        seen.append(self.name)
        return real(self, target)

    monkeypatch.setattr(Path, "replace", spy)
    with httpx.Client() as client:
        files = HttpPictureFiles(tmp_path / "pictures", client)
        files.download(URL)
        files.download(URL)
    assert len(set(seen)) == 2 and all(n.endswith(".part") for n in seen)
    assert files.path_for(URL).read_bytes() == PNG and not list((tmp_path / "pictures").glob("*.part"))


@respx.mock
def test_a_failed_replace_leaves_no_temp_file(tmp_path, monkeypatch):
    respx.get(URL).respond(200, content=PNG)

    def fail(self, target):
        raise PermissionError("in use")

    monkeypatch.setattr(Path, "replace", fail)
    with httpx.Client() as client, pytest.raises(PictureError):
        HttpPictureFiles(tmp_path / "pictures", client).download(URL)
    assert not list((tmp_path / "pictures").iterdir())


@pytest.mark.regression
def test_a_trickling_server_hits_the_overall_deadline():
    """Only each read had a timeout: a server sending a byte at a time could hold the download for ever."""

    class Slow(httpx.SyncByteStream):
        def __iter__(self):
            for _ in range(5):
                time.sleep(0.05)
                yield b"x"

    client = httpx.Client(transport=httpx.MockTransport(lambda r: httpx.Response(200, stream=Slow())))
    with client, pytest.raises(PictureError, match="took longer"):
        picture_files.fetch_picture(client, URL, deadline_s=0.08)
