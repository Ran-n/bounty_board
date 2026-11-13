#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:28.390090
Revised: 2026/11/13 14:04:25.253854

User settings, plus the UI state worth keeping between runs (filters, tab,
window placement). Secrets (SMTP password, Telegram token) are not here: they
live in the OS credential store (``SecretVault``, adapters/keyring_vault.py).
"""

from dataclasses import asdict, dataclass, field, fields, is_dataclass
from typing import Any

from bounty_board.domain.events import REGIONAL
from bounty_board.domain.store_events import ALL_STORE_EVENT_KINDS, alert_kind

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
    def is_set(self) -> bool:
        return self.latitude is not None and self.longitude is not None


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
    going: str = ""
    """Who's going filter: empty = everything, ``GOING_ANYONE`` = any saved player, else one player's ID."""
    expanded: list[int] = field(default_factory=list)
    """IDs of the tournaments whose change history is open."""
    prizes_open: list[int] = field(default_factory=list)
    """IDs of the tournaments whose prizes are open."""
    players_open: list[int] = field(default_factory=list)
    """IDs of the tournaments whose saved players are open."""


GOING_ANYONE = "*"


EVENT_ORDERS = ("soon", "published")


@dataclass(slots=True)
class EventFilters:
    query: str = ""
    show_removed: bool = False
    order: str = "soon"
    """``EVENT_ORDERS``: "soon" (coming up soonest first, then on now, over and undated) or "published" (newest
    first seen first)."""
    levels: list[str] | None = None
    """Event levels picked (``events.EVENT_LEVELS``); ``None`` = every level."""


@dataclass(slots=True)
class StoreFilters:
    query: str = ""
    favourites_only: bool = False
    show_past: bool = False
    types: list[str] | None = None
    """Store event types picked; ``None`` = every type."""
    open_store: int | None = None
    """TCG+ ID of the store whose page is open on the Stores tab; ``None`` = the event list."""
    registered: str = ""
    """Registered filter: empty = every event, ``GOING_ANYONE`` = any player signed in to TCG+, else one player's
    ID; only the events those players are entered in on TCG+ show."""
    open_details: list[int] = field(default_factory=list)
    """TCG+ IDs of the store events whose details are open, on the Stores tab and the Map tab's store panel."""
    more_details: list[int] = field(default_factory=list)
    """Those of ``open_details`` whose second step ("More details") is open too."""
    radius_km: int | None = None
    """Radius picked on the Stores tab; ``None`` = the one in settings (``StoreEventSettings.radius_km``)."""
    history_open: list[int] = field(default_factory=list)
    """TCG+ IDs of the store events whose change history is open on the Stores tab."""


PRODUCT_ORDERS = ("coming_soon", "announced")


@dataclass(slots=True)
class ProductFilters:
    query: str = ""
    categories: list[str] | None = None
    """Product categories picked; ``None`` = every category."""
    upcoming_only: bool = False
    """Only products not out yet."""
    order: str = "coming_soon"
    """``PRODUCT_ORDERS``: "coming_soon" (not out yet first, by release date) or "announced" (newest first)."""
    open_product: int | None = None
    """ID of the product whose page is open on the Products tab; ``None`` = the list."""
    picked_picture: str = ""
    """Link of the picture shown big on the open product's page; empty = the first one."""


@dataclass(slots=True)
class MapFilters:
    regions: list[str] | None = None
    """Region chips picked on the Map tab; ``None`` = every region."""
    types: list[str] | None = None
    """Tournament types picked on the Map tab; ``None`` = every type."""
    stores: bool = False
    """Store events shown on the Map tab."""
    center_latitude: float | None = None
    center_longitude: float | None = None
    zoom: float | None = None
    """Where the camera was left; ``None`` until the map has been moved (then every pin is framed)."""
    selected: int | None = None
    """ID of the first tournament at the pin whose panel is open; ``None`` = no tournament panel."""
    selected_store: int | None = None
    """TCG+ ID of the store whose panel is open; ``None`` = no store panel."""
    prizes_open: list[int] = field(default_factory=list)
    """IDs of the tournaments whose prizes are open in the panel."""
    players_open: list[int] = field(default_factory=list)
    """IDs of the tournaments whose saved players are open in the panel."""
    shared_events: list[int] = field(default_factory=list)
    shared_stores: list[int] = field(default_factory=list)
    """Tournament and store IDs listed in the panel for a shared pin zooming can't split; both empty = no list."""


@dataclass(slots=True)
class AlertsState:
    open: list[int] = field(default_factory=list)
    """IDs of the notifications expanded on the Alerts tab."""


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
    stores: StoreFilters = field(default_factory=StoreFilters)
    products: ProductFilters = field(default_factory=ProductFilters)
    map: MapFilters = field(default_factory=MapFilters)
    alerts: AlertsState = field(default_factory=AlertsState)
    window: WindowPlacement = field(default_factory=WindowPlacement)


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
