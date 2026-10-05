#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:26.489832
Revised: 2026/10/04 16:56:00.613854

Ports: every channel (toast, email, Telegram) implements
``Notifier`` and raises ``NotifyError`` when delivery fails.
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


class Notifier(Protocol):
    channel: str

    def is_enabled(self, settings: Settings) -> bool: ...

    def send(self, message: Message, settings: Settings) -> None: ...


class ChatFinder(Protocol):
    def find_chat_id(self) -> str: ...
