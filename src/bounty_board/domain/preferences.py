#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.390090
Revised: 2026/10/04 16:56:02.739460

User settings. Secrets (SMTP password, Telegram token) are not here: they
live in the OS credential store (``SecretVault``, adapters/keyring_vault.py).
"""

from dataclasses import asdict, dataclass, field, fields, is_dataclass
from typing import Any

KNOWN_REGIONS = ("Europe", "North America", "Oceania", "Latin America")
ALL_REGIONS = "*"


@dataclass(slots=True)
class EmailSettings:
    enabled: bool = False
    sender: str = ""
    recipient: str = ""
    smtp_host: str = "smtp.gmail.com"
    smtp_port: int = 465


@dataclass(slots=True)
class TelegramSettings:
    enabled: bool = False
    chat_id: str = ""


@dataclass(slots=True)
class HomeLocation:
    label: str = ""
    latitude: float | None = None
    longitude: float | None = None

    @property
    def is_set(self) -> bool:
        return self.latitude is not None and self.longitude is not None


@dataclass(slots=True)
class AlertSettings:
    new_events: bool = True
    new_regionals: bool = True
    changes: bool = True
    removals: bool = True
    reminders: bool = True
    registration_opening: bool = True


@dataclass(slots=True)
class Settings:
    regions: list[str] = field(default_factory=lambda: ["Europe"])
    event_keywords: list[str] = field(default_factory=list)
    remind_days_before: int = 14
    check_interval_hours: int = 6
    registration_lead_minutes: int = 30
    toast_enabled: bool = True
    alerts: AlertSettings = field(default_factory=AlertSettings)
    email: EmailSettings = field(default_factory=EmailSettings)
    telegram: TelegramSettings = field(default_factory=TelegramSettings)
    home: HomeLocation = field(default_factory=HomeLocation)
    max_distance_km: int = 0
    start_at_logon: bool = False
    theme: str = "gruvbox"

    def follows_region(self, region: str) -> bool:
        wanted = {r.casefold() for r in self.regions}
        return ALL_REGIONS in wanted or region.casefold() in wanted

    def matches_keywords(self, text: str) -> bool:
        keywords = [k.casefold() for k in self.event_keywords if k.strip()]
        return not keywords or any(k in text.casefold() for k in keywords)


def to_dict(settings: Settings) -> dict[str, Any]:
    return asdict(settings)


def from_dict(data: dict[str, Any]) -> Settings:
    """Build settings from stored JSON; unknown keys are ignored, missing ones get defaults."""
    return _build(Settings, data)


def _build(cls: type, data: Any) -> Any:
    if not isinstance(data, dict):
        raise TypeError(f"{cls.__name__} expects an object, got {type(data).__name__}")
    values = {}
    default = cls()
    for f in fields(cls):
        if f.name not in data:
            continue
        current = getattr(default, f.name)
        values[f.name] = _build(type(current), data[f.name]) if is_dataclass(current) else data[f.name]
    return cls(**values)
