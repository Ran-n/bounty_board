#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:20.928653
Revised: 2026/11/02 08:41:12.152666

``SavedPhotos``: the error that reaches the screen is translated and carries no address.
"""

import io
import logging

import httpx
import pytest
from PIL import Image

from bounty_board.adapters.notifiers import photos
from bounty_board.adapters.notifiers.photos import SavedPhotos
from bounty_board.adapters.picture_files import HttpPictureFiles
from bounty_board.application.ports.notify import NotifyError
from bounty_board.application.ports.pictures import PictureError
from bounty_board.i18n import t

URL = "https://x.test/products/op18/img_item01.webp?_=abc"


def _webp() -> bytes:
    out = io.BytesIO()
    Image.new("RGBA", (4, 4), (1, 2, 3, 255)).save(out, format="WEBP")
    return out.getvalue()


@pytest.mark.regression
def test_the_error_shown_to_the_user_has_no_url_or_exception_text(tmp_path, caplog):
    """NotifyError carried 'picture <url>: <exception>' and the Alerts tab showed it as it was."""
    client = httpx.Client(transport=httpx.MockTransport(lambda r: httpx.Response(404)))
    folders = [HttpPictureFiles(tmp_path / "pictures", client)]
    with (
        caplog.at_level(logging.WARNING, logger="bounty_board.adapters.notifiers.photos"),
        pytest.raises(NotifyError) as fetch_failed,
    ):
        SavedPhotos(folders, client).jpeg(URL)
    assert str(fetch_failed.value) == t("notify.photo.unavailable")
    assert "x.test" not in str(fetch_failed.value) and "404" not in str(fetch_failed.value)
    assert "https://x.test/products/op18/img_item01.webp" in caplog.text and "_=abc" not in caplog.text
    assert [r.levelno for r in caplog.records] == [logging.WARNING]


@pytest.mark.regression
def test_an_unreadable_saved_copy_is_a_translated_error(tmp_path, caplog):
    client = httpx.Client(transport=httpx.MockTransport(lambda r: httpx.Response(200, content=_webp())))
    folder = HttpPictureFiles(tmp_path / "pictures", client)
    folder.download(URL)
    folder.path_for(URL).write_bytes(b"not a picture")
    with (
        caplog.at_level(logging.WARNING, logger="bounty_board.adapters.notifiers.photos"),
        pytest.raises(NotifyError) as unreadable,
    ):
        SavedPhotos([folder], client).jpeg(URL)
    assert str(unreadable.value) == t("notify.photo.unreadable")
    assert "_=abc" not in caplog.text and caplog.records


BAD_URL = "http://[bad/picture.webp?_=secret"
"""``urlsplit`` raises ValueError on it (an unclosed IPv6 bracket)."""


class _SavedAt:
    """A picture folder that has a copy of every address, at ``path``."""

    def __init__(self, path) -> None:
        self._path = path

    def local_path(self, url: str):
        return self._path


@pytest.mark.regression
def test_an_address_that_cannot_be_split_still_gives_the_translated_fetch_error(monkeypatch, caplog):
    """Logging the address called ``urlsplit`` inside the except block; its ValueError replaced the NotifyError."""

    def fail(client, url, timeout):
        raise PictureError("HTTP 404 Not Found")

    monkeypatch.setattr(photos, "fetch_picture", fail)
    with (
        caplog.at_level(logging.WARNING, logger="bounty_board.adapters.notifiers.photos"),
        pytest.raises(NotifyError) as failed,
    ):
        SavedPhotos([], httpx.Client()).jpeg(BAD_URL)
    assert str(failed.value) == t("notify.photo.unavailable")
    assert photos.BAD_ADDRESS in caplog.text and "secret" not in caplog.text
    assert [r.levelno for r in caplog.records] == [logging.WARNING]


@pytest.mark.regression
def test_an_address_that_cannot_be_split_still_gives_the_translated_unreadable_error(tmp_path, caplog):
    broken = tmp_path / "copy.webp"
    broken.write_bytes(b"not a picture")
    with (
        caplog.at_level(logging.WARNING, logger="bounty_board.adapters.notifiers.photos"),
        pytest.raises(NotifyError) as unreadable,
    ):
        SavedPhotos([_SavedAt(broken)], httpx.Client()).jpeg(BAD_URL)
    assert str(unreadable.value) == t("notify.photo.unreadable")
    assert photos.BAD_ADDRESS in caplog.text and "secret" not in caplog.text


@pytest.mark.parametrize(
    ("url", "shown"),
    [
        ("https://x.test/a/b.webp?_=abc", "https://x.test/a/b.webp"),
        ("https://user:pw@x.test/a.webp", "https://x.test/a.webp"),
        ("http://[bad", photos.BAD_ADDRESS),
    ],
)
def test_plain_shows_no_query_or_user_info(url, shown):
    assert photos._plain(url) == shown
