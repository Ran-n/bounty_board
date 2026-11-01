#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:15.778809
Revised: 2026/11/01 17:05:19.809005
"""

import sys

import keyring
import pytest
from keyring.backend import KeyringBackend
from keyring.errors import KeyringError, PasswordDeleteError

from bounty_board.adapters.keyring_vault import KeyringVault, native_backend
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


def test_a_given_backend_is_used_instead_of_keyrings_choice(backend):
    given = MemoryKeyring()
    vault = KeyringVault("test-service", backend=given)
    vault.set("token", "s3cret")
    assert vault.get("token") == "s3cret"
    assert given.store == {("test-service", "token"): "s3cret"} and backend.store == {}


def test_the_native_backend_is_the_windows_credential_manager(monkeypatch):
    from keyring.backends.Windows import WinVaultKeyring

    monkeypatch.setattr(sys, "platform", "win32")
    assert isinstance(native_backend(), WinVaultKeyring)
    monkeypatch.setattr(sys, "platform", "linux")
    assert native_backend() is None
