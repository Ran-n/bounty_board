#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:50:18.690751
Revised: 2026/10/09 18:29:36.668044

Port: local copies of pictures (prizes, products), so they show without the official site.
"""

from typing import Protocol


class PictureError(Exception):
    """A picture could not be downloaded or saved."""


class PictureFiles(Protocol):
    def has(self, url: str) -> bool: ...

    def download(self, url: str) -> None:
        """Save the picture at ``url``; raises ``PictureError`` when that fails."""
        ...

    def local_path(self, url: str) -> str | None:
        """Where the saved picture is (an absolute path the window can load), or ``None`` when there is none.

        A path rather than the bytes: the window reads the file itself, so a tab of many pictures doesn't send
        every one of them through the app."""
        ...
