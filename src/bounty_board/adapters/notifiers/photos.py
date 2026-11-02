#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 22:58:55.401728
Revised: 2026/11/02 08:40:57.931764

Pictures as Telegram takes them. The official site serves WebP, which
Telegram won't reliably fetch and show as a photo by URL, so the app uploads
a JPEG made from its own saved copy (product or prize pictures). A picture
with no copy yet (it is saved after the check that found it) is fetched for
the upload alone, leaving the saving to its own folder's lookup.
"""

import io
import logging
from collections.abc import Sequence
from urllib.parse import urlsplit

import httpx
from PIL import Image

from bounty_board.adapters.picture_files import IMAGE_ERRORS, TIMEOUT_S, fetch_picture
from bounty_board.application.ports.notify import NotifyError
from bounty_board.application.ports.pictures import PictureError, PictureFiles
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.adapters.notifiers.photos")

QUALITY = 90
BAD_ADDRESS = "<bad address>"
"""What the log shows for a picture address that can't be parsed."""
MAX_SIDE = 2560
"""Telegram shrinks bigger photos anyway; capping here keeps uploads small."""


class SavedPhotos:
    def __init__(self, saved: Sequence[PictureFiles], client: httpx.Client, timeout_s: float = TIMEOUT_S) -> None:
        """``saved`` are the folders of saved pictures, looked in in order."""
        self._saved = saved
        self._client = client
        self._timeout = timeout_s

    def jpeg(self, url: str) -> bytes:
        """The picture at ``url`` as JPEG bytes; raises ``NotifyError`` when it can't be had or read."""
        path = next((p for files in self._saved if (p := files.local_path(url))), None)
        try:
            with Image.open(path or io.BytesIO(self._fetch(url))) as picture:
                picture.thumbnail((MAX_SIDE, MAX_SIDE))
                rgb = _on_white(picture)
        except IMAGE_ERRORS as ex:
            logger.warning("picture %s unreadable: %s", _plain(url), ex)
            raise NotifyError(t("notify.photo.unreadable")) from ex
        out = io.BytesIO()
        rgb.save(out, format="JPEG", quality=QUALITY)
        logger.debug("picture %s made into a %d-byte JPEG", _plain(url), out.tell())
        return out.getvalue()

    def _fetch(self, url: str) -> bytes:
        try:
            return fetch_picture(self._client, url, self._timeout)
        except PictureError as ex:
            logger.warning("picture %s unavailable: %s", _plain(url), ex)
            raise NotifyError(t("notify.photo.unavailable")) from ex


def _plain(url: str) -> str:
    """``url`` without its query string and user info, for the log (the message shown to the user carries no
    address at all). Called while another error is being handled, so it never raises: an address that can't be
    split is shown as ``BAD_ADDRESS``."""
    try:
        parts = urlsplit(url)
    except ValueError:  # e.g. "http://[bad": an unclosed IPv6 bracket
        return BAD_ADDRESS
    return f"{parts.scheme}://{parts.netloc.rpartition('@')[2]}{parts.path}"


def _on_white(picture: Image.Image) -> Image.Image:
    """JPEG has no transparency: transparent parts become white rather than black."""
    rgba = picture.convert("RGBA")
    flat = Image.new("RGB", rgba.size, "white")
    flat.paste(rgba, mask=rgba.getchannel("A"))
    return flat
