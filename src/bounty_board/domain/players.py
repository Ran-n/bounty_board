#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.614382
Revised: 2026/10/07 18:34:26.823629

Players whose details get typed into tournament registration forms.

Saved so each field can be copied with one click while registering. Pure
data and validation, no I/O.
"""

import datetime as dt
import re
from dataclasses import dataclass, fields, replace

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


def player_field_label(name: str) -> str:
    """Display name of a player field in the language in use."""
    return t(f"player.field.{name}")


_EMAIL = re.compile(r"[^@\s]+@[^@\s]+\.[^@\s]+")
_PHONE = re.compile(r"\+?[\d ()./-]{6,20}")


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

    @property
    def display_name(self) -> str:
        return self.full_name or self.username or t("player.unnamed")

    @property
    def full_name(self) -> str:
        return " ".join(p for p in (self.first_name, self.last_name) if p)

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

    def cleaned(self) -> Player:
        """Same player with every text field stripped of surrounding spaces and the phone country upper case."""
        stripped = replace(self, **{f.name: getattr(self, f.name).strip() for f in fields(self) if f.name != "id"})
        return replace(stripped, phone_country=stripped.phone_country.upper())


def field_error(name: str, value: str, today: dt.date) -> str | None:
    """Why ``value`` can't be saved in field ``name``; ``None`` when it can (empty is always fine)."""
    value = value.strip()
    if not value:
        return None
    if name == "email" and not _EMAIL.fullmatch(value):
        return t("player.error.email")
    if name == "phone_country" and phone_country(value) is None:
        return t("player.error.phone_country")
    if name == "country" and country_named(value) is None:
        return t("player.error.country")
    if name == "phone" and not _PHONE.fullmatch(value):
        return t("player.error.phone")
    if name == "bandai_id" and not value.isdigit():
        return t("player.error.bandai_id")
    if name == "birth_date":
        try:
            born = dt.date.fromisoformat(value)
        except ValueError:
            return t("player.error.birth_date")
        if born > today:
            return t("player.error.future")
    return None
