#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:50:18.756563
Revised: 2026/10/05 12:50:31.177049

Use case: keep a local copy of every prize picture.

After each check, pictures not saved yet are downloaded. Saved copies are
never deleted, so pictures stay viewable offline and after the site drops them.
"""

import logging
import threading

from bounty_board.application.ports.pictures import PictureError, PictureFiles
from bounty_board.application.ports.store import UnitOfWorkFactory

logger = logging.getLogger("bounty_board.application.prize_pictures")


class PrizePictures:
    def __init__(self, uow: UnitOfWorkFactory, files: PictureFiles) -> None:
        self._uow = uow
        self._files = files

    def fill_missing(self, stop: threading.Event) -> int:
        """Download every stored prize picture without a local copy; returns how many were saved."""
        saved = 0
        for url in self._missing():
            if stop.is_set():
                logger.info("prize picture downloads interrupted after %d", saved)
                break
            try:
                self._files.download(url)
            except PictureError:
                continue  # logged by the adapter; the next check tries again
            saved += 1
        if saved:
            logger.info("saved %d prize picture(s)", saved)
        return saved

    def image(self, url: str) -> str | bytes:
        """What to show for ``url``: the saved copy when there is one, else the URL itself."""
        return self._files.read(url) or url

    def _missing(self) -> list[str]:
        with self._uow() as uow:
            galleries = uow.prizes.pictures()
        urls = dict.fromkeys(url for gallery in galleries.values() for picture in gallery for url in picture.urls)
        return [url for url in urls if not self._files.has(url)]
