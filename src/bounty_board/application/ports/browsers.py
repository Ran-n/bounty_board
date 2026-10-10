#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 00:26:30.673699
Revised: 2026/10/10 00:27:07.387406

Port: the web browsers installed on the PC, and opening a link in one of them.
"""

from dataclasses import dataclass
from pathlib import Path
from typing import Protocol


@dataclass(frozen=True, slots=True)
class InstalledBrowser:
    key: str
    """The browser's registry key name (under StartMenuInternet): what the settings save."""
    name: str
    """The name the browser gives itself, for the settings list."""
    executable: Path


class BrowserLaunchError(Exception):
    """The browser could not be started; the message starts with its name."""


class BrowserCatalog(Protocol):
    def installed(self) -> list[InstalledBrowser]: ...

    def launch(self, browser: InstalledBrowser, url: str) -> None:
        """Open ``url`` in ``browser``; raises ``BrowserLaunchError``."""
        ...
