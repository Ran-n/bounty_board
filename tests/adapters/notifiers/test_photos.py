#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 22:58:55.482775
Revised: 2026/11/01 17:05:18.862528

SavedPhotos with the real picture files adapter: the app's saved WebP copy
(product or prize), or the picture fetched when there is none yet, made into
a JPEG Telegram shows as a photo.
"""

import io

import httpx
import pytest
from PIL import Image

from bounty_board.adapters.notifiers.photos import MAX_SIDE, SavedPhotos
from bounty_board.adapters.picture_files import HttpPictureFiles
from bounty_board.application.ports.notify import NotifyError

URL = "https://x.test/products/op18/img_item01.webp?_=abc"


def _webp(size: tuple[int, int], colour: tuple[int, int, int, int]) -> bytes:
    out = io.BytesIO()
    Image.new("RGBA", size, colour).save(out, format="WEBP")
    return out.getvalue()


def _client(respond, calls: list | None = None) -> httpx.Client:
    def handler(request: httpx.Request) -> httpx.Response:
        if calls is not None:
            calls.append(request)
        return respond(request)

    return httpx.Client(transport=httpx.MockTransport(handler))


def _folders(tmp_path, client: httpx.Client) -> list[HttpPictureFiles]:
    return [HttpPictureFiles(tmp_path / name, client) for name in ("product_pictures", "prize_pictures")]


def _opened(jpeg: bytes) -> Image.Image:
    picture = Image.open(io.BytesIO(jpeg))
    picture.load()
    return picture


def _red(request: httpx.Request) -> httpx.Response:
    return httpx.Response(200, content=_webp((40, 30), (200, 0, 0, 255)))


@pytest.mark.parametrize("folder", [0, 1])
def test_a_saved_webp_in_either_folder_becomes_a_jpeg_without_fetching_again(tmp_path, folder):
    calls: list = []
    client = _client(_red, calls)
    folders = _folders(tmp_path, client)
    folders[folder].download(URL)
    picture = _opened(SavedPhotos(folders, client).jpeg(URL))
    assert (picture.format, picture.size, picture.mode) == ("JPEG", (40, 30), "RGB")
    assert len(calls) == 1


def test_a_picture_not_saved_yet_is_fetched_but_not_filed_anywhere(tmp_path):
    client = _client(_red)
    folders = _folders(tmp_path, client)
    assert _opened(SavedPhotos(folders, client).jpeg(URL)).format == "JPEG"
    assert not any(f.has(URL) for f in folders)


def test_transparency_turns_white_and_big_pictures_shrink(tmp_path):
    client = _client(lambda r: httpx.Response(200, content=_webp((MAX_SIDE * 2, 100), (0, 0, 0, 0))))
    picture = _opened(SavedPhotos(_folders(tmp_path, client), client).jpeg(URL))
    assert picture.size[0] == MAX_SIDE and all(c > 240 for c in picture.getpixel((5, 5)))


@pytest.mark.parametrize(
    "respond", [lambda r: httpx.Response(404), lambda r: httpx.Response(200, content=b"not a picture")]
)
def test_a_picture_that_cant_be_had_or_read_is_a_notify_error(tmp_path, respond):
    client = _client(respond)
    with pytest.raises(NotifyError, match="picture https://x.test/products/op18"):
        SavedPhotos(_folders(tmp_path, client), client).jpeg(URL)


@pytest.mark.regression
def test_a_decompression_bomb_is_a_notify_error_not_a_crash(tmp_path, monkeypatch):
    """PIL's DecompressionBombError is not an OSError and used to escape from jpeg()."""
    path = tmp_path / "saved.webp"
    path.write_bytes(_webp((40, 30), (1, 2, 3, 255)))

    class Saved:
        def local_path(self, url: str) -> str:
            return str(path)

    monkeypatch.setattr(Image, "MAX_IMAGE_PIXELS", 2)
    with pytest.raises(NotifyError, match="picture https://x.test/products/op18"):
        SavedPhotos([Saved()], _client(_red)).jpeg(URL)


@pytest.mark.regression
def test_a_fetched_challenge_page_is_a_notify_error(tmp_path):
    """The fetch used to hand any 2xx body on; it is now checked to be a picture and capped in size."""
    client = _client(lambda r: httpx.Response(200, content=b"<html>Just a moment</html>"))
    with pytest.raises(NotifyError, match="not a readable picture"):
        SavedPhotos(_folders(tmp_path, client), client).jpeg(URL)
