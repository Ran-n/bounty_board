#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.614382
Revised: 2026/10/05 15:19:32.613822

Players whose details get typed into tournament registration forms.

Saved so each field can be copied with one click while registering. Pure
data and validation, no I/O.
"""

import datetime as dt
import re
from dataclasses import dataclass, fields, replace

from bounty_board.domain.phone_countries import country_named, phone_country

PLAYER_FIELDS = (
    ("first_name", "First name"),
    ("last_name", "Last name"),
    ("bandai_id", "Player ID"),
    ("username", "Username"),
    ("email", "Email"),
    ("phone_country_code", "Phone country code"),
    ("phone", "Phone"),
    ("country", "Country"),
    ("birth_date", "Date of birth"),
)
"""Copyable fields with their labels, in the order registration forms usually ask for them.
``phone_country_code`` is derived from ``phone_country``, the field actually saved."""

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
        return self.full_name or self.username or "Unnamed player"

    @property
    def full_name(self) -> str:
        return " ".join(p for p in (self.first_name, self.last_name) if p)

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
        return "Enter an email like name@example.com"
    if name == "phone_country" and phone_country(value) is None:
        return "Pick the phone's country from the list"
    if name == "country" and country_named(value) is None:
        return "Pick the country from the list"
    if name == "phone" and not _PHONE.fullmatch(value):
        return "Use digits, spaces and an optional leading +"
    if name == "bandai_id" and not value.isdigit():
        return "The player ID is digits only"
    if name == "birth_date":
        try:
            born = dt.date.fromisoformat(value)
        except ValueError:
            return "Use YYYY-MM-DD, e.g. 2001-04-23"
        if born > today:
            return "The date is in the future"
    return None
