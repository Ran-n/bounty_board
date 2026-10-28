#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 00:26:30.673699
Revised: 2026/10/28 10:35:13.387197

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
    """The browser could not be started; ``browser`` is its name, the message says why (for the log)."""

    def __init__(self, browser: str, reason: str) -> None:
        super().__init__(f"{browser}: {reason}")
        self.browser = browser


class BrowserCatalog(Protocol):
    def installed(self) -> list[InstalledBrowser]: ...

    def launch(self, browser: InstalledBrowser, url: str) -> None:
        """Open ``url`` in ``browser``; raises ``BrowserLaunchError``."""
        ...
