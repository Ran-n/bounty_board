#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:50:18.826269
Revised: 2026/10/09 18:29:36.743864

``PictureFiles`` on disk (one folder per kind of picture): one file per picture URL, named by the URL's BLAKE3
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
        try:
            response = self._client.get(
                url, headers={"User-Agent": USER_AGENT}, timeout=self._timeout, follow_redirects=True
            )
            response.raise_for_status()
        except httpx.HTTPError as ex:
            reason = one_line(ex)
            logger.warning("%s %s unavailable: %s", self._kind, url, reason)
            raise PictureError(f"{url}: {reason}") from ex
        target = self.path_for(url)
        partial = target.with_name(target.name + ".part")
        try:
            self._dir.mkdir(parents=True, exist_ok=True)
            partial.write_bytes(response.content)
            partial.replace(target)
        except OSError as ex:
            logger.error("saving %s %s to %s failed: %s", self._kind, url, target, ex)
            raise PictureError(f"{url}: {ex}") from ex
        logger.debug("saved %s %s (%d bytes)", self._kind, url, len(response.content))

    def local_path(self, url: str) -> str | None:
        path = self.path_for(url)
        return str(path.resolve()) if path.is_file() else None

    def path_for(self, url: str) -> Path:
        suffix = PurePosixPath(urlsplit(url).path).suffix.lower()
        return self._dir / (blake3(url.encode()).hexdigest() + (suffix if _EXTENSION.match(suffix) else ".img"))
