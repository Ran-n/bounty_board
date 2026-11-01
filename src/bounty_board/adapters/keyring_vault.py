#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.260818
Revised: 2026/11/01 17:05:12.849516

``SecretVault`` backed by the OS credential store (Windows Credential Manager).

On Windows the store is named directly (``native_backend``): left to itself,
keyring picks one by reading the entry points of every installed package,
which took seconds of a cold start from a spinning disk. Elsewhere, or
without a backend given, keyring's own choice is used.
"""

import logging
import sys

import keyring
from keyring.backend import KeyringBackend
from keyring.errors import KeyringError, PasswordDeleteError

from bounty_board.application.ports.settings import SecretVaultError

logger = logging.getLogger("bounty_board.adapters.keyring_vault")

SERVICE = "bounty_board"


def native_backend() -> KeyringBackend | None:
    """Windows Credential Manager on Windows; ``None`` elsewhere, so keyring detects the store."""
    if sys.platform != "win32":
        return None
    from keyring.backends.Windows import WinVaultKeyring  # noqa: PLC0415 - Windows only

    return WinVaultKeyring()


class KeyringVault:
    def __init__(self, service: str = SERVICE, backend: KeyringBackend | None = None) -> None:
        self._service = service
        self._backend = backend

    def get(self, name: str) -> str:
        try:
            return self._store().get_password(self._service, name) or ""
        except KeyringError as ex:
            logger.error("reading secret %s failed: %s", name, ex)
            raise SecretVaultError(str(ex)) from ex

    def set(self, name: str, value: str) -> None:
        try:
            if value:
                self._store().set_password(self._service, name, value)
            else:
                self._store().delete_password(self._service, name)
        except PasswordDeleteError:
            logger.debug("secret %s was not stored; nothing to clear", name)
        except KeyringError as ex:
            logger.error("writing secret %s failed: %s", name, ex)
            raise SecretVaultError(str(ex)) from ex
        logger.info("secret %s %s", name, "stored" if value else "cleared")

    def _store(self) -> KeyringBackend:
        return self._backend if self._backend is not None else keyring.get_keyring()
