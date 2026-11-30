#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.390090
Revised: 2026/11/15 21:50:47.040309

User settings, plus the UI state worth keeping between runs (filters, tab,
window placement). Secrets (SMTP password, Telegram token) are not here: they
live in the OS credential store (``SecretVault``, adapters/keyring_vault.py).
"""

from dataclasses import asdict, dataclass, field, fields, is_dataclass
from typing import Any

from bounty_board.domain.events import REGIONAL
from bounty_board.domain.store_event_kinds import (
    ALL_STORE_EVENT_KINDS,
    KINDS_KNOWN_UNTIL_0_18,
    alert_kind,
    upgrade_alert_kinds,
)
from bounty_board.domain.view_state import ViewState

KNOWN_REGIONS = ("Europe", "North America", "Oceania", "Latin America", "Middle East")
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
    def point(self) -> tuple[float, float] | None:
        """(latitude, longitude), or ``None`` while the home location has none."""
        if self.latitude is None or self.longitude is None:
            return None
        return self.latitude, self.longitude

    @property
    def is_set(self) -> bool:
        return self.point is not None


@dataclass(slots=True)
class AlertSettings:
    new_events: bool = True
    new_regionals: bool = True
    changes: bool = True
    removals: bool = True
    """Events and tournaments gone before their dates were over, and cancelled store events."""
    ended: bool = False
    """Events and tournaments gone because their dates are over: off by default, as they need nothing done."""
    reminders: bool = True
    reminders_entered_only: bool = False
    """Reminders only for the tournaments a saved player is going to and the store events a player signed in to
    TCG+ is entered in."""
    registration_opening: bool = True
    tournament_types: list[str] = field(default_factory=lambda: [REGIONAL])
    """Tournament types that alert (Regional, Treasure Cup, ...); the others only show in the app."""
    new_store_events: bool = True
    new_products: bool = True
    product_releases: bool = True
    """A reminder before a product comes out, and an alert on its release day."""


MAX_STORE_RADIUS_KM = 500
"""TCG+ searches any radius around a point; past this one a search could outgrow the pages read per search."""


@dataclass(slots=True)
class StoreEventSettings:
    """Store events from Bandai TCG+, searched around the home location."""

    enabled: bool = True
    radius_km: int = 25
    """Events this close to home are tracked and listed; the Stores tab can list another radius for a while."""
    alert_radius_km: int = 10
    """Events this close to home alert; 0 = only favourite stores alert."""
    favourite_stores: list[int] = field(default_factory=list)
    """TCG+ organizer IDs whose events alert whatever the distance."""
    remind_days_before: int = 1
    alert_kinds: list[str] = field(default_factory=lambda: list(ALL_STORE_EVENT_KINDS))
    """Store event types that alert (Store Tournament, Pre-release, ...), favourite stores included."""
    known_kinds: list[str] = field(default_factory=lambda: list(ALL_STORE_EVENT_KINDS))
    """The types the app knew when these settings were saved: a type added since then alerted under "Other"
    until now, so on loading it is ticked exactly when "Other" is (``upgrade_store_kinds``)."""

    def alerts_for(self, store_id: int, distance_km: float | None, kind: str) -> bool:
        return self.kind_alerts(kind) and self.near_enough(store_id, distance_km)

    def kind_alerts(self, kind: str) -> bool:
        """Whether events of this type alert; a type named from its own title follows "Other"."""
        return alert_kind(kind) in self.alert_kinds

    def near_enough(self, store_id: int, distance_km: float | None) -> bool:
        """Whether the store is a favourite or within the alert radius, whatever the event type."""
        if store_id in self.favourite_stores:
            return True
        return self.alert_radius_km > 0 and distance_km is not None and distance_km <= self.alert_radius_km


@dataclass(slots=True)
class UpdateSettings:
    check: bool = True
    """Look for a new version of the app at start and once a day."""
    skipped: str = ""
    """The version the user chose to skip (``0.16.0``); only a newer one is offered again. Empty = none."""


@dataclass(slots=True)
class Settings:
    regions: list[str] = field(default_factory=lambda: ["Europe"])
    event_keywords: list[str] = field(default_factory=list)
    remind_days_before: int = 14
    release_remind_days_before: int = 1
    """Days before a product comes out to remind; 0 = only the release day alert."""
    check_interval_hours: int = 24
    registration_lead_minutes: int = 30
    toast_enabled: bool = True
    alerts: AlertSettings = field(default_factory=AlertSettings)
    email: EmailSettings = field(default_factory=EmailSettings)
    telegram: TelegramSettings = field(default_factory=TelegramSettings)
    home: HomeLocation = field(default_factory=HomeLocation)
    stores: StoreEventSettings = field(default_factory=StoreEventSettings)
    start_at_logon: bool = False
    close_to_tray: bool = False
    """Closing the window hides it to the tray instead of quitting."""
    theme: str = "gruvbox"
    language: str = ""
    """Language code (``en``, ``es``...); empty = follow the system language."""
    browser: str = ""
    """Registry key of the browser that opens links (StartMenuInternet); empty = the Windows default."""
    debug_log: bool = False
    """Detailed (DEBUG) lines from the app in the log, for troubleshooting; ``LOG_LEVEL`` overrides it."""
    updates: UpdateSettings = field(default_factory=UpdateSettings)
    view: ViewState = field(default_factory=ViewState)

    def follows_region(self, region: str) -> bool:
        wanted = {r.casefold() for r in self.regions}
        return ALL_REGIONS in wanted or region.casefold() in wanted

    @property
    def store_radius_km(self) -> int:
        """Radius the store events are listed within: the Stores tab's, else the one in settings."""
        return self.view.stores.radius_km or self.stores.radius_km

    @property
    def store_search_radius_km(self) -> int:
        """Radius TCG+ is searched within: the wider of the listed one and the one in settings, so alerts keep
        coming from the whole area in settings while the Stores tab is narrowed."""
        return max(self.store_radius_km, self.stores.radius_km)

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
    return _build(Settings, _upgraded(data))


def _upgraded(data: Any) -> Any:
    """Stored JSON brought up to date: store event types learnt since it was saved follow its "Other" choice."""
    stores = data.get("stores") if isinstance(data, dict) else None
    if not isinstance(stores, dict) or not isinstance(stores.get("alert_kinds"), list):
        return data
    known = stores.get("known_kinds")
    if not isinstance(known, list):
        known = KINDS_KNOWN_UNTIL_0_18
    kinds = upgrade_alert_kinds(stores["alert_kinds"], known)
    return {**data, "stores": {**stores, "alert_kinds": kinds, "known_kinds": list(ALL_STORE_EVENT_KINDS)}}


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
