#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.614382
Revised: 2026/11/15 02:47:42.506513

Players whose details get typed into tournament registration forms.

Saved so each field can be copied with one click while registering, plus
where each player wants the alerts about their own events. Pure data and
validation, no I/O.
"""

import datetime as dt
import re
from dataclasses import dataclass, fields, replace
from typing import Self

from bounty_board.domain.phone_countries import country_named, phone_country
from bounty_board.i18n import t

PLAYER_FIELDS = (
    "first_name",
    "last_name",
    "bandai_id",
    "username",
    "email",
    "phone_country_code",
    "phone",
    "country",
    "birth_date",
)
"""Copyable fields, in the order registration forms usually ask for them.
``phone_country_code`` is derived from ``phone_country``, the field actually saved."""

ALERT_SWITCHES = ("email_alerts", "telegram_alerts")
"""The on/off fields: whether a player gets their own alerts on each channel."""


def player_field_label(name: str) -> str:
    """Display name of a player field in the language in use."""
    return t(f"player.field.{name}")


_EMAIL = re.compile(r"[^@\s]+@[^@\s]+\.[^@\s]+")
_PHONE = re.compile(r"\+?[\d ()./-]{6,20}")
_CHAT_ID = re.compile(r"-?\d{1,20}", re.ASCII)
"""A Telegram chat ID: a person's is positive, a group's negative."""
_BANDAI_ID = re.compile(r"[0-9]+")
_BIRTH_DATE = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}")
"""Exactly YYYY-MM-DD: ``date.fromisoformat`` also takes "20000101" and "2000-W01-1"."""


@dataclass(frozen=True, slots=True)
class Player:
    id: int | None = None
    """``None`` until saved."""
    first_name: str = ""
    last_name: str = ""
    bandai_id: str = ""
    username: str = ""
    email: str = ""
    phone_country: str = ""
    """ISO code of the phone's country (e.g. ES), or empty."""
    phone: str = ""
    country: str = ""
    """Country name as listed in ``PHONE_COUNTRIES`` (what registration forms ask for), or empty."""
    birth_date: str = ""
    """ISO date (YYYY-MM-DD) or empty."""
    email_alerts: bool = False
    """Email this player the alerts about their own events."""
    alert_email: str = ""
    """Where their alerts go; empty = ``email``."""
    telegram_chat_id: str = ""
    """Telegram chat their alerts go to (through the app's bot), kept while ``telegram_alerts`` is off."""
    telegram_alerts: bool = False
    """Send this player the alerts about their own events on Telegram."""

    @property
    def alert_address(self) -> str:
        """Where their alert emails go: ``alert_email``, else their own ``email``."""
        return self.alert_email or self.email

    @property
    def contacts(self) -> dict[str, str]:
        """Where this player gets the alerts about their own events, per notifier channel."""
        found = {
            "email": self.alert_address if self.email_alerts else "",
            "telegram": self.telegram_chat_id if self.telegram_alerts else "",
        }
        return {channel: address for channel, address in found.items() if address}

    @property
    def display_name(self) -> str:
        return self.full_name or self.username or t("player.unnamed")

    @property
    def full_name(self) -> str:
        return " ".join(p for p in (self.first_name, self.last_name) if p)

    @property
    def stored_id(self) -> int:
        """The id the store gave the player. Only a player not yet saved has none, and nothing that reads a saved
        player (a card, a save, a delete) can be given one: that is raised here, not passed on as ``None``."""
        if self.id is None:
            raise ValueError(f"player {self.display_name!r} has no stored id yet")
        return self.id

    @property
    def handle(self) -> str:
        """What the player goes by in who's going: their username, else their name."""
        return self.username or self.display_name

    @property
    def phone_country_code(self) -> str:
        """Dialling code of the phone's country (e.g. +34); empty when no country is picked."""
        country = phone_country(self.phone_country)
        return country.dial_code if country else ""

    @property
    def full_phone(self) -> str:
        """The phone with its dialling code in front, when both are known."""
        return " ".join(p for p in (self.phone_country_code, self.phone) if p) if self.phone else ""

    def cleaned(self) -> Self:
        """Same player with every text field stripped of surrounding spaces and the phone country upper case."""
        texts = {f.name: v.strip() for f in fields(self) if isinstance(v := getattr(self, f.name), str)}
        stripped = replace(self, **texts)
        return replace(stripped, phone_country=stripped.phone_country.upper())


def field_error(name: str, value: str, today: dt.date) -> str | None:
    """Why ``value`` can't be saved in field ``name``; ``None`` when it can (empty is always fine)."""
    value = value.strip()
    if not value:
        return None
    if name in ("email", "alert_email") and not _EMAIL.fullmatch(value):
        return t("player.error.email")
    if name == "telegram_chat_id" and not _CHAT_ID.fullmatch(value):
        return t("player.error.telegram_chat_id")
    if name == "phone_country" and phone_country(value) is None:
        return t("player.error.phone_country")
    if name == "country" and country_named(value) is None:
        return t("player.error.country")
    if name == "phone" and not _PHONE.fullmatch(value):
        return t("player.error.phone")
    if name == "bandai_id" and not _BANDAI_ID.fullmatch(value):
        return t("player.error.bandai_id")
    if name == "birth_date":
        born = _birth_date(value)
        if born is None:
            return t("player.error.birth_date")
        if born > today:
            return t("player.error.future")
    return None


def _birth_date(value: str) -> dt.date | None:
    """The date of a YYYY-MM-DD ``value``; ``None`` for any other shape or a day that doesn't exist."""
    if not _BIRTH_DATE.fullmatch(value):
        return None
    try:
        return dt.date.fromisoformat(value)
    except ValueError:
        return None


EDITABLE_FIELDS = tuple(f.name for f in fields(Player) if f.type is str)
"""The text fields ``Players.set_field`` can save: not the id, the derived ``phone_country_code`` or the switches."""
