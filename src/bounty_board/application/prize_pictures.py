#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:50:18.756563
Revised: 2026/10/09 18:29:36.349057

Use case: keep a local copy of every prize picture (see ``SavedPictures``).
"""

from bounty_board.application.ports.pictures import PictureFiles
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.application.saved_pictures import SavedPictures


class PrizePictures(SavedPictures):
    def __init__(self, uow: UnitOfWorkFactory, files: PictureFiles) -> None:
        super().__init__(files, "prize")
        self._uow = uow

    def _wanted(self) -> list[str]:
        with self._uow() as uow:
            galleries = uow.prizes.pictures()
        return [url for gallery in galleries.values() for picture in gallery for url in picture.urls]
