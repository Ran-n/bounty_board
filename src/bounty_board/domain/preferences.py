#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.390090
Revised: 2026/10/05 11:14:42.635774

User settings, plus the UI state worth keeping between runs (filters, tab,
window placement). Secrets (SMTP password, Telegram token) are not here: they
live in the OS credential store (``SecretVault``, adapters/keyring_vault.py).
"""

from dataclasses import asdict, dataclass, field, fields, is_dataclass
from typing import Any

from bounty_board.domain.events import REGIONAL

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
    tournament_types: list[str] = field(default_factory=lambda: [REGIONAL])
    """Tournament types that alert (Regional, Treasure Cup, ...); the others only show in the app."""


@dataclass(slots=True)
class RegionalFilters:
    query: str = ""
    regions: list[str] | None = None
    """Region chips picked on the Regionals tab; ``None`` until first changed (then followed regions apply)."""
    show_past: bool = False
    show_removed: bool = False
    max_distance_km: int = 0
    """0 = any distance."""
    types: list[str] | None = None
    """Tournament types picked; ``None`` = every type."""


@dataclass(slots=True)
class EventFilters:
    query: str = ""
    show_removed: bool = False


@dataclass(slots=True)
class MapFilters:
    regions: list[str] | None = None
    """Region chips picked on the Map tab; ``None`` = every region."""
    types: list[str] | None = None
    """Tournament types picked on the Map tab; ``None`` = every type."""


@dataclass(slots=True)
class WindowPlacement:
    width: float = 1180
    height: float = 820
    left: float | None = None
    top: float | None = None
    """``None`` until the window has been moved: the OS places it."""
    maximized: bool = False


@dataclass(slots=True)
class ViewState:
    tab: str = "regionals"
    regionals: RegionalFilters = field(default_factory=RegionalFilters)
    events: EventFilters = field(default_factory=EventFilters)
    map: MapFilters = field(default_factory=MapFilters)
    window: WindowPlacement = field(default_factory=WindowPlacement)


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
    start_at_logon: bool = False
    close_to_tray: bool = False
    """Closing the window hides it to the tray instead of quitting."""
    theme: str = "gruvbox"
    view: ViewState = field(default_factory=ViewState)

    def follows_region(self, region: str) -> bool:
        wanted = {r.casefold() for r in self.regions}
        return ALL_REGIONS in wanted or region.casefold() in wanted

    def alerts_for(self, region: str, tournament: str) -> bool:
        """Whether a tournament of this type in this region is worth an alert."""
        return self.follows_region(region) and tournament in self.alerts.tournament_types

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
