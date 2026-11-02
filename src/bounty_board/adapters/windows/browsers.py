#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/10 00:26:30.821508
Revised: 2026/11/02 08:40:59.772927

``BrowserCatalog`` from the registry: the browsers Windows lists under
``SOFTWARE\\Clients\\StartMenuInternet`` (where its own "Default apps" page finds
them), per user first, then for the whole machine. A link opens by starting
the browser's executable with the URL as its only argument.
"""

import logging
import subprocess
from collections.abc import Callable
from pathlib import Path

from bounty_board.application.ports.browsers import BrowserLaunchError, InstalledBrowser
from bounty_board.domain.web_links import is_web_link

logger = logging.getLogger("bounty_board.adapters.windows.browsers")

CLIENTS_KEY = r"SOFTWARE\Clients\StartMenuInternet"
COMMAND_KEY = r"shell\open\command"
DETACHED = getattr(subprocess, "DETACHED_PROCESS", 0x8) | getattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0x200)
"""Start the browser on its own: no console, and closing the app doesn't close it."""


def executable(command: str) -> Path | None:
    """The program an open command runs: the quoted first token, or everything up to the first ``.exe``."""
    command = command.strip()
    if command.startswith('"'):
        end = command.find('"', 1)
        return Path(command[1:end]) if end > 1 else None
    end = command.lower().find(".exe")
    return Path(command[: end + 4]) if end > 0 else None


class RegistryBrowsers:
    def __init__(self, registry=None, popen: Callable[..., object] = subprocess.Popen) -> None:
        if registry is None:
            import winreg as registry  # Windows-only module, imported only when used
        self._reg = registry
        self._popen = popen

    def installed(self) -> list[InstalledBrowser]:
        found: dict[str, InstalledBrowser] = {}
        for hive, label in ((self._reg.HKEY_CURRENT_USER, "HKCU"), (self._reg.HKEY_LOCAL_MACHINE, "HKLM")):
            for browser in self._hive(hive, label):
                found.setdefault(browser.key, browser)  # the per-user entry wins
        return list(found.values())

    def launch(self, browser: InstalledBrowser, url: str) -> None:
        if not is_web_link(url):  # "-flag" would be read by the browser as an option, "file:" opens local files
            logger.warning(
                "refusing to open a link that isn't http(s) in %s", browser.name
            )  # never the link: logs go into diagnostics
            raise BrowserLaunchError(browser.name, "not an http(s) link")
        try:
            # A list, never a shell string: the URL can't become part of a command.
            self._popen([str(browser.executable), url], close_fds=True, creationflags=DETACHED)
        except OSError as ex:
            raise BrowserLaunchError(browser.name, str(ex)) from ex

    def _hive(self, hive, label: str) -> list[InstalledBrowser]:
        try:
            root = self._reg.OpenKey(hive, CLIENTS_KEY)
        except FileNotFoundError:
            logger.debug("no browsers registered under %s", label)
            return []
        except OSError as ex:
            logger.warning("could not read the browsers under %s: %s", label, ex)
            return []
        with root:
            found = (self._browser(root, key) for key in self._subkeys(root))
            return [b for b in found if b is not None]

    def _subkeys(self, root) -> list[str]:
        names = []
        while True:
            try:
                names.append(self._reg.EnumKey(root, len(names)))
            except OSError:  # winreg ends an enumeration by raising
                return names

    def _browser(self, root, key: str) -> InstalledBrowser | None:
        try:
            with self._reg.OpenKey(root, key) as entry:
                name = self._default(entry) or key
                with self._reg.OpenKey(entry, COMMAND_KEY) as command_key:
                    command = self._default(command_key)
        except OSError:
            logger.debug("browser %s has no open command; skipped", key)
            return None
        exe = executable(command)
        if exe is None:
            logger.debug("browser %s: can't read the command %r; skipped", key, command)
            return None
        if not exe.is_file():
            logger.debug("browser %s: %s doesn't exist; skipped", key, exe)
            return None
        return InstalledBrowser(key=key, name=name, executable=exe)

    def _default(self, key) -> str:
        try:
            value, _ = self._reg.QueryValueEx(key, "")
        except FileNotFoundError:
            return ""
        return str(value).strip()
