#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 18:29:35.796571
Revised: 2026/11/01 17:05:15.203797

Local copies of pictures from the official site, shared by every kind of
picture the app shows (prizes, products).

``fill_missing`` downloads the pictures a subclass wants (``_wanted``) that
have no copy yet, as a background lookup after each check; ``image`` gives
the UI the saved copy when there is one, else the URL. Downloads run side by
side (``DOWNLOADS_AT_ONCE``). Saved copies are never deleted, so pictures
stay viewable offline and after the site drops them.
"""

import logging
import threading
from abc import ABC, abstractmethod
from collections.abc import Iterable

from bounty_board.application.fan_out import fan_out
from bounty_board.application.ports.pictures import PictureError, PictureFiles

logger = logging.getLogger("bounty_board.application.saved_pictures")

DOWNLOADS_AT_ONCE = 8
"""Pictures come from the official site's CDN, which takes this many at once without complaint."""


class SavedPictures(ABC):
    def __init__(self, files: PictureFiles, kind: str) -> None:
        """``kind`` names the pictures in the log ("prize", "product")."""
        self._files = files
        self._kind = kind

    def fill_missing(self, stop: threading.Event) -> int:
        """Download every wanted picture without a local copy; returns how many were saved."""
        return self.save(self._wanted(), stop)

    def save(self, urls: Iterable[str], stop: threading.Event | None = None) -> int:
        """Download those of ``urls`` without a local copy, until ``stop`` is set; returns how many were saved.

        A failed download is logged by the adapter and skipped: the next check tries again.
        """
        missing = [url for url in dict.fromkeys(urls) if not self._files.has(url)]
        saved = tried = 0
        for outcome in fan_out(missing, self._files.download, DOWNLOADS_AT_ONCE, f"{self._kind}-picture", stop):
            tried += 1
            if isinstance(outcome.error, PictureError):
                continue
            outcome.result()
            saved += 1
        if tried < len(missing):  # fan_out ends early only when stopped
            logger.info("%s picture downloads interrupted after %d", self._kind, saved)
        if saved:
            logger.info("saved %d %s picture(s)", saved, self._kind)
        return saved

    def has(self, url: str) -> bool:
        return self._files.has(url)

    def image(self, url: str) -> str:
        """What to show for ``url``: the saved copy's path when there is one, else the URL itself."""
        return self._files.local_path(url) or url

    @abstractmethod
    def _wanted(self) -> list[str]:
        """Every picture worth a local copy, saved or not."""
