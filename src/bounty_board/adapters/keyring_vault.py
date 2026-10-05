#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.260818
Revised: 2026/10/04 16:56:00.324419

``SecretVault`` backed by the OS credential store (Windows Credential Manager).
"""

import logging

import keyring
from keyring.errors import KeyringError, PasswordDeleteError

from bounty_board.application.ports.settings import SecretVaultError

logger = logging.getLogger("bounty_board.adapters.keyring_vault")

SERVICE = "bounty_board"


class KeyringVault:
    def __init__(self, service: str = SERVICE) -> None:
        self._service = service

    def get(self, name: str) -> str:
        try:
            return keyring.get_password(self._service, name) or ""
        except KeyringError as ex:
            logger.error("reading secret %s failed: %s", name, ex)
            raise SecretVaultError(str(ex)) from ex

    def set(self, name: str, value: str) -> None:
        try:
            if value:
                keyring.set_password(self._service, name, value)
            else:
                keyring.delete_password(self._service, name)
        except PasswordDeleteError:
            logger.debug("secret %s was not stored; nothing to clear", name)
        except KeyringError as ex:
            logger.error("writing secret %s failed: %s", name, ex)
            raise SecretVaultError(str(ex)) from ex
        logger.info("secret %s %s", name, "stored" if value else "cleared")
