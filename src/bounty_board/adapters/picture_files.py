#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:50:18.826269
Revised: 2026/11/15 00:17:36.457957

``PictureFiles`` on disk (one folder per kind of picture): one file per picture URL, named by the URL's BLAKE3
hash plus the URL's extension, written atomically (temp file, then rename).
"""

import io
import logging
import re
import tempfile
import time
from pathlib import Path, PurePosixPath
from urllib.parse import urlsplit

import httpx
from blake3 import blake3
from PIL import Image

from bounty_board.adapters.http_errors import one_line, safe_url
from bounty_board.adapters.http_identity import USER_AGENT
from bounty_board.application.ports.pictures import PictureError

logger = logging.getLogger("bounty_board.adapters.picture_files")

TIMEOUT_S = 20.0
DEADLINE_S = 120.0
"""Longest a whole download may take: ``TIMEOUT_S`` limits each read, so a trickling server could hold it on."""
MAX_PICTURE_BYTES = 20 * 1024 * 1024
"""A picture bigger than this is refused while downloading, not held in memory first."""
IMAGE_ERRORS = (OSError, ValueError, SyntaxError, Image.DecompressionBombError)
"""What PIL raises on bytes that aren't a picture (``UnidentifiedImageError`` is an ``OSError``), are cut short or
claim an absurd size."""
_EXTENSION = re.compile(r"^\.[a-z0-9]{1,5}$")


class HttpPictureFiles:
    def __init__(
        self, directory: Path, client: httpx.Client, timeout_s: float = TIMEOUT_S, kind: str = "prize picture"
    ) -> None:
        """``kind`` names the pictures in the log ("prize picture", "product picture")."""
        self._dir = directory
        self._client = client
        self._timeout = timeout_s
        self._kind = kind

    def has(self, url: str) -> bool:
        return self.path_for(url).is_file()

    def download(self, url: str) -> None:
        shown = safe_url(url)
        try:
            content = fetch_picture(self._client, url, self._timeout)
        except PictureError as ex:
            logger.warning("%s %s unavailable: %s", self._kind, shown, ex)
            raise PictureError(f"{shown}: {ex}") from ex
        target = self.path_for(url)
        partial: Path | None = None
        try:
            self._dir.mkdir(parents=True, exist_ok=True)
            # its own temp file: two threads fetching the same URL must not write one shared .part
            with tempfile.NamedTemporaryFile(
                dir=self._dir, prefix=target.name + ".", suffix=".part", delete=False
            ) as f:
                partial = Path(f.name)
                f.write(content)
            partial.replace(target)
        except OSError as ex:
            logger.error("saving %s %s to %s failed: %s", self._kind, shown, target, ex)
            if partial is not None:
                partial.unlink(missing_ok=True)
            raise PictureError(f"{shown}: {ex}") from ex
        logger.debug("saved %s %s (%d bytes)", self._kind, shown, len(content))

    def local_path(self, url: str) -> str | None:
        path = self.path_for(url)
        return str(path.resolve()) if path.is_file() else None

    def path_for(self, url: str) -> Path:
        suffix = PurePosixPath(urlsplit(url).path).suffix.lower()
        return self._dir / (blake3(url.encode()).hexdigest() + (suffix if _EXTENSION.match(suffix) else ".img"))


def fetch_picture(
    client: httpx.Client, url: str, timeout_s: float = TIMEOUT_S, deadline_s: float = DEADLINE_S
) -> bytes:
    """The picture at ``url``; raises ``PictureError`` (saying why, without the URL) when it can't be had, is
    over ``MAX_PICTURE_BYTES`` or isn't a picture (an HTML challenge page answers 200 too)."""
    chunks: list[bytes] = []
    size = 0
    deadline = time.monotonic() + deadline_s
    try:
        with client.stream(
            "GET", url, headers={"User-Agent": USER_AGENT}, timeout=timeout_s, follow_redirects=True
        ) as response:
            response.raise_for_status()
            for chunk in response.iter_bytes():
                if time.monotonic() > deadline:
                    raise PictureError(f"took longer than {deadline_s:g} s")
                size += len(chunk)
                if size > MAX_PICTURE_BYTES:
                    raise PictureError(f"bigger than {MAX_PICTURE_BYTES // 1024 // 1024} MB")
                chunks.append(chunk)
    except (httpx.HTTPError, httpx.InvalidURL) as ex:  # a scraped address httpx cannot even parse
        raise PictureError(one_line(ex)) from ex
    content = b"".join(chunks)
    try:
        with Image.open(io.BytesIO(content)) as picture:
            picture.verify()
    except IMAGE_ERRORS as ex:
        raise PictureError(f"not a readable picture ({type(ex).__name__})") from ex
    return content
