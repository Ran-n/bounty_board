#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 22:58:55.401728
Revised: 2026/10/27 23:07:12.821874

Pictures as Telegram takes them. The official site serves WebP, which
Telegram won't reliably fetch and show as a photo by URL, so the app uploads
a JPEG made from its own saved copy (product or prize pictures). A picture
with no copy yet (it is saved after the check that found it) is fetched for
the upload alone, leaving the saving to its own folder's lookup.
"""

import io
import logging
from collections.abc import Sequence

import httpx
from PIL import Image, UnidentifiedImageError

from bounty_board.adapters.http_errors import one_line
from bounty_board.adapters.picture_files import TIMEOUT_S, USER_AGENT
from bounty_board.application.ports.notify import NotifyError
from bounty_board.application.ports.pictures import PictureFiles

logger = logging.getLogger("bounty_board.adapters.notifiers.photos")

QUALITY = 90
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
        except (OSError, UnidentifiedImageError) as ex:
            raise NotifyError(f"picture {url}: {ex}") from ex
        out = io.BytesIO()
        rgb.save(out, format="JPEG", quality=QUALITY)
        logger.debug("picture %s made into a %d-byte JPEG", url, out.tell())
        return out.getvalue()

    def _fetch(self, url: str) -> bytes:
        try:
            response = self._client.get(
                url, headers={"User-Agent": USER_AGENT}, timeout=self._timeout, follow_redirects=True
            )
            response.raise_for_status()
        except httpx.HTTPError as ex:
            raise NotifyError(f"picture {url}: {one_line(ex)}") from ex
        return response.content


def _on_white(picture: Image.Image) -> Image.Image:
    """JPEG has no transparency: transparent parts become white rather than black."""
    rgba = picture.convert("RGBA")
    flat = Image.new("RGB", rgba.size, "white")
    flat.paste(rgba, mask=rgba.getchannel("A"))
    return flat
