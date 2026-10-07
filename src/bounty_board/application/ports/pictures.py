#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 12:50:18.690751
Revised: 2026/10/05 12:50:31.114045

Port: local copies of prize pictures, so they show without the official site.
"""

from typing import Protocol


class PictureError(Exception):
    """A picture could not be downloaded or saved."""


class PictureFiles(Protocol):
    def has(self, url: str) -> bool: ...

    def download(self, url: str) -> None:
        """Save the picture at ``url``; raises ``PictureError`` when that fails."""
        ...

    def read(self, url: str) -> bytes | None:
        """The saved picture, or ``None`` when there is no (readable) copy."""
        ...
