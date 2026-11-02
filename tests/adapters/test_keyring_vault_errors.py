#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:21.891681
Revised: 2026/11/02 08:41:13.071199

``KeyringVault`` when the backend raises something that is not a ``KeyringError`` (pywintypes.error on Windows).
"""

import pytest
from keyring.backend import KeyringBackend

from bounty_board.adapters.keyring_vault import KeyringVault
from bounty_board.application.ports.settings import SecretVaultError


class PywinError(Exception):
    """Stands for pywintypes.error: not a KeyringError."""


class RawFailingKeyring(KeyringBackend):
    priority = 1

    def get_password(self, service, username):
        raise PywinError(5, "CredRead", "Access is denied.")

    def set_password(self, service, username, password):
        raise PywinError(5, "CredWrite", "Access is denied.")

    def delete_password(self, service, username):
        raise PywinError(5, "CredDelete", "Access is denied.")


@pytest.mark.regression
def test_a_raw_backend_error_becomes_a_vault_error_and_is_logged(caplog):
    """pywintypes.error (not a KeyringError) escaped get/set, skipping SecretVaultError and the log."""
    vault = KeyringVault("test-service", backend=RawFailingKeyring())
    with caplog.at_level("ERROR", logger="bounty_board.adapters.keyring_vault"):
        with pytest.raises(SecretVaultError, match="PywinError"):
            vault.get("token")
        with pytest.raises(SecretVaultError, match="PywinError"):
            vault.set("token", "s3cret")
        with pytest.raises(SecretVaultError, match="PywinError"):
            vault.set("token", "")
    assert len(caplog.records) == 3
    assert all(r.name == "bounty_board.adapters.keyring_vault" and r.levelname == "ERROR" for r in caplog.records)
    assert "s3cret" not in caplog.text
