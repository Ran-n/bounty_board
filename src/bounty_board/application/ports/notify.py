#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.489832
Revised: 2026/10/27 23:07:13.364251

Ports: every channel (toast, email, Telegram) implements
``Notifier`` and raises ``NotifyError`` when delivery fails. Email and
Telegram are also ``PersonalNotifier``s, sending a player their own alerts.
A channel with ``per_alert`` gets each alert of a batch as its own message.
"""

from dataclasses import dataclass
from typing import Protocol

from bounty_board.domain.preferences import Settings


class NotifyError(Exception):
    """A channel failed to deliver a message."""


@dataclass(frozen=True, slots=True)
class Message:
    """One delivery: a short headline list for toasts plus the full text for email/Telegram."""

    title: str
    headlines: tuple[str, ...]
    body: str
    link: str
    image: str = ""
    """URL of a picture of what the message is about (a product, a tournament's prize); empty when there is none."""


class Notifier(Protocol):
    channel: str
    per_alert: bool
    """Send each alert of a batch as its own message (a chat reads better so, and each can carry its picture)."""

    def is_enabled(self, settings: Settings) -> bool: ...

    def send(self, message: Message, settings: Settings) -> None: ...


class PersonalNotifier(Protocol):
    """A channel that can also reach a player at their own address, through the account set up in settings."""

    channel: str
    per_alert: bool

    def send_to(self, address: str, message: Message, settings: Settings) -> None: ...

    def main_address(self, settings: Settings) -> str:
        """Where the main channel sends every alert; ``""`` while it is off."""
        ...


class ChatFinder(Protocol):
    def find_chat_id(self) -> str: ...
