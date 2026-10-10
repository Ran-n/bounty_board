#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 00:26:30.747411
Revised: 2026/10/10 00:27:07.460440

Use case: which browser opens the app's links. Empty in the settings means
the Windows default browser; a saved browser that is no longer installed
falls back to the default too, and the setting is kept for when it returns.
"""

import logging

from bounty_board.application.ports.browsers import BrowserCatalog, InstalledBrowser
from bounty_board.application.ports.settings import SettingsRepository

logger = logging.getLogger("bounty_board.application.browsers")


class Browsers:
    def __init__(self, catalog: BrowserCatalog, settings: SettingsRepository) -> None:
        self._catalog = catalog
        self._settings = settings
        self._warned = False
        """The missing-browser warning was logged this run."""

    def installed(self) -> list[InstalledBrowser]:
        """The installed browsers, by name ignoring case."""
        return sorted(self._catalog.installed(), key=lambda b: b.name.casefold())

    def chosen(self) -> InstalledBrowser | None:
        """The saved browser, or ``None`` for the Windows default (nothing saved, or no longer installed)."""
        key = self._settings.current.browser
        if not key:
            return None
        found = next((b for b in self._catalog.installed() if b.key == key), None)
        if found is None and not self._warned:
            logger.warning("chosen browser %s is not installed; using the default", key)
            self._warned = True
        return found

    def missing(self) -> bool:
        """A browser is saved but isn't installed any more."""
        key = self._settings.current.browser
        return bool(key) and all(b.key != key for b in self._catalog.installed())

    def choose(self, key: str) -> None:
        """Save the browser that opens links; an empty key means the Windows default."""

        def change(s):
            s.browser = key

        self._settings.update(change)
        self._warned = False
        logger.info("links open in %s", key or "the default")

    def open(self, url: str) -> bool:
        """Open ``url`` in the chosen browser; ``False`` when the caller should use the default.

        Raises ``BrowserLaunchError`` when the chosen browser won't start.
        """
        browser = self.chosen()
        if browser is None:
            return False
        self._catalog.launch(browser, url)
        logger.debug("opened %s in %s", url, browser.name)
        return True
