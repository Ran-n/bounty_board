#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:50:18.960517
Revised: 2026/11/15 00:18:08.972907

``HttpPictureFiles`` against mocked HTTP and a temporary folder.
"""

import io
import logging

import httpx
import pytest
import respx
from blake3 import blake3
from PIL import Image

from bounty_board.adapters import picture_files
from bounty_board.adapters.http_identity import USER_AGENT
from bounty_board.adapters.picture_files import HttpPictureFiles
from bounty_board.application.ports.pictures import PictureError

URL = "https://img.test/prizes/Playmat.WEBP?v=2"
SHOWN = "https://img.test/prizes/Playmat.WEBP?…"
"""``URL`` as log lines and errors show it: without its query."""


def _png(size: tuple[int, int] = (4, 3)) -> bytes:
    out = io.BytesIO()
    Image.new("RGB", size, "red").save(out, format="PNG")
    return out.getvalue()


PNG = _png()


@pytest.fixture
def files(tmp_path):
    with httpx.Client() as client:
        yield HttpPictureFiles(tmp_path / "pictures", client)


@respx.mock
def test_download_saves_under_the_urls_blake3_name(files, tmp_path):
    route = respx.get(URL).respond(200, content=PNG)
    assert not files.has(URL) and files.local_path(URL) is None
    files.download(URL)
    path = tmp_path / "pictures" / (blake3(URL.encode()).hexdigest() + ".webp")
    assert files.path_for(URL) == path and path.read_bytes() == PNG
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
    assert record.getMessage() == f"prize picture {SHOWN} unavailable: HTTP 404 Not Found"


@respx.mock
def test_network_error_raises(files):
    respx.get(URL).mock(side_effect=httpx.ConnectError("offline"))
    with pytest.raises(PictureError, match="offline"):
        files.download(URL)


@respx.mock
def test_unwritable_folder_raises(tmp_path):
    respx.get(URL).respond(200, content=PNG)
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
    assert caplog.records[-1].getMessage() == f"product picture {SHOWN} unavailable: HTTP 404 Not Found"


@pytest.mark.regression
@respx.mock
@pytest.mark.parametrize("body", [b"<html>Just a moment...</html>", PNG[:20], b""])
def test_a_2xx_answer_that_is_not_a_picture_is_refused_and_not_saved(files, body, caplog):
    """An HTML challenge page or a cut-off body used to be saved as the picture and never fetched again."""
    respx.get(URL).respond(200, content=body)
    with pytest.raises(PictureError, match="not a readable picture"):
        files.download(URL)
    assert not files.has(URL) and not list(files.path_for(URL).parent.glob("*"))
    assert "prize picture" in caplog.text and "unavailable" in caplog.text


@pytest.mark.regression
@respx.mock
def test_a_picture_over_the_size_cap_is_refused_while_downloading(files, monkeypatch):
    """A download used to be held whole in memory and saved whatever its size."""
    monkeypatch.setattr(picture_files, "MAX_PICTURE_BYTES", len(PNG) - 1)
    respx.get(URL).respond(200, content=PNG)
    with pytest.raises(PictureError, match="bigger than"):
        files.download(URL)
    assert not files.has(URL)


@pytest.mark.regression
@respx.mock
def test_a_decompression_bomb_is_a_picture_error(files, monkeypatch):
    """PIL's DecompressionBombError is not an OSError and used to escape."""
    monkeypatch.setattr(Image, "MAX_IMAGE_PIXELS", 2)
    respx.get(URL).respond(200, content=PNG)
    with pytest.raises(PictureError, match="DecompressionBombError"):
        files.download(URL)
    assert not files.has(URL)


@pytest.mark.regression
def test_an_address_httpx_cannot_parse_is_a_picture_error(files):
    """httpx raises InvalidURL, which isn't an HTTPError, for a scraped address with a control character: it
    escaped the download as a raw error."""
    with pytest.raises(PictureError):
        files.download("https://img.test/a\x00b.png")
    assert not files.has("https://img.test/a\x00b.png")


@respx.mock
def test_a_failed_download_names_the_picture_without_its_query(files, caplog):
    """Queries can carry tokens: log lines and errors show the address without one."""
    respx.get(URL).mock(return_value=httpx.Response(404))
    with caplog.at_level(logging.WARNING), pytest.raises(PictureError) as error:
        files.download(URL)
    assert "https://img.test/prizes/Playmat.WEBP?…" in str(error.value) and "v=2" not in str(error.value)
    assert "v=2" not in caplog.text
