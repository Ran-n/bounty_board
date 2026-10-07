#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:50:18.826269
Revised: 2026/10/07 14:44:36.828412

``PictureFiles`` on disk: one file per picture URL, named by the URL's BLAKE3
hash plus the URL's extension, written atomically (temp file, then rename).
"""

import logging
import re
from pathlib import Path, PurePosixPath
from urllib.parse import urlsplit

import httpx
from blake3 import blake3

from bounty_board.adapters.http_errors import one_line
from bounty_board.application.ports.pictures import PictureError

logger = logging.getLogger("bounty_board.adapters.picture_files")

USER_AGENT = "Mozilla/5.0 (bounty_board; event watcher)"
TIMEOUT_S = 20.0
_EXTENSION = re.compile(r"^\.[a-z0-9]{1,5}$")


class HttpPictureFiles:
    def __init__(self, directory: Path, client: httpx.Client, timeout_s: float = TIMEOUT_S) -> None:
        self._dir = directory
        self._client = client
        self._timeout = timeout_s

    def has(self, url: str) -> bool:
        return self.path_for(url).is_file()

    def download(self, url: str) -> None:
        try:
            response = self._client.get(
                url, headers={"User-Agent": USER_AGENT}, timeout=self._timeout, follow_redirects=True
            )
            response.raise_for_status()
        except httpx.HTTPError as ex:
            reason = one_line(ex)
            logger.warning("prize picture %s unavailable: %s", url, reason)
            raise PictureError(f"{url}: {reason}") from ex
        target = self.path_for(url)
        partial = target.with_name(target.name + ".part")
        try:
            self._dir.mkdir(parents=True, exist_ok=True)
            partial.write_bytes(response.content)
            partial.replace(target)
        except OSError as ex:
            logger.error("saving prize picture %s to %s failed: %s", url, target, ex)
            raise PictureError(f"{url}: {ex}") from ex
        logger.debug("saved prize picture %s (%d bytes)", url, len(response.content))

    def read(self, url: str) -> bytes | None:
        path = self.path_for(url)
        if not path.is_file():
            return None
        try:
            return path.read_bytes()
        except OSError as ex:
            logger.warning("reading saved prize picture %s failed: %s", path, ex)
            return None

    def path_for(self, url: str) -> Path:
        suffix = PurePosixPath(urlsplit(url).path).suffix.lower()
        return self._dir / (blake3(url.encode()).hexdigest() + (suffix if _EXTENSION.match(suffix) else ".img"))
