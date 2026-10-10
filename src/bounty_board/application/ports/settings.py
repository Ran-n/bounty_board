#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.563455
Revised: 2026/10/08 14:07:03.820869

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

    def update(self, change: Callable[[Settings], None]) -> Settings: ...

    def subscribe(self, listener: Callable[[Settings], None]) -> None: ...
