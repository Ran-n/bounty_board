#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.563455
Revised: 2026/11/15 00:17:45.211743

Ports: user preferences and the secrets that must not sit in plain files.
"""

from collections.abc import Callable
from typing import Protocol

from bounty_board.domain.preferences import Settings

SMTP_PASSWORD = "smtp_password"
TELEGRAM_TOKEN = "telegram_token"


def tcg_plus_token(player_id: int) -> str:
    """Secret name of one saved player's TCG+ session token."""
    return f"tcg_plus_token_{player_id}"


def tcg_plus_account(player_id: int) -> str:
    """Secret name of the TCG+ account a saved player is signed in as (kept beside the token)."""
    return f"tcg_plus_account_{player_id}"


class SecretVaultError(Exception):
    """The secret store refused a read or write."""


class SecretVault(Protocol):
    def get(self, name: str) -> str: ...

    def set(self, name: str, value: str) -> None: ...


class SettingsRepository(Protocol):
    @property
    def current(self) -> Settings: ...

    @property
    def load_error(self) -> str: ...

    def update(self, change: Callable[[Settings], None]) -> Settings:
        """Apply ``change`` now and return the new settings; the file is written later, in the background.

        Raises ``PermissionError`` when the file was locked at start-up (nothing is changed then)."""
        ...

    def subscribe(self, listener: Callable[[Settings], object]) -> None:
        """Be told of every change, on the thread that made it (the listener's return value is ignored)."""
        ...

    def subscribe_write_failed(self, listener: Callable[[Exception], None]) -> None:
        """Be told when a change could not be written to the file (on the writer's thread)."""
        ...

    def close(self) -> None:
        """Write what is pending and stop the writer; called once, at shutdown."""
        ...
