#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:15.778809
Revised: 2026/10/04 16:56:04.999561
"""

import keyring
import pytest
from keyring.backend import KeyringBackend
from keyring.errors import KeyringError, PasswordDeleteError

from bounty_board.adapters.keyring_vault import KeyringVault
from bounty_board.application.ports.settings import SecretVaultError


class MemoryKeyring(KeyringBackend):
    priority = 1

    def __init__(self) -> None:
        super().__init__()
        self.store: dict[tuple[str, str], str] = {}
        self.broken = False

    def get_password(self, service, username):
        if self.broken:
            raise KeyringError("locked")
        return self.store.get((service, username))

    def set_password(self, service, username, password):
        if self.broken:
            raise KeyringError("locked")
        self.store[(service, username)] = password

    def delete_password(self, service, username):
        if (service, username) not in self.store:
            raise PasswordDeleteError("missing")
        del self.store[(service, username)]


@pytest.fixture
def backend():
    previous = keyring.get_keyring()
    memory = MemoryKeyring()
    keyring.set_keyring(memory)
    yield memory
    keyring.set_keyring(previous)


def test_set_get_clear(backend):
    vault = KeyringVault("test-service")
    assert vault.get("token") == ""
    vault.set("token", "s3cret")
    assert vault.get("token") == "s3cret" and backend.store[("test-service", "token")] == "s3cret"
    vault.set("token", "")
    assert vault.get("token") == ""


def test_clearing_missing_secret_is_fine(backend):
    KeyringVault("test-service").set("never-set", "")


def test_backend_errors_surface(backend):
    backend.broken = True
    vault = KeyringVault("test-service")
    with pytest.raises(SecretVaultError):
        vault.get("token")
    with pytest.raises(SecretVaultError):
        vault.set("token", "x")
