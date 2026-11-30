#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/15 21:50:46.526270
Revised: 2026/11/15 21:53:59.843440

UI state kept between runs, as part of the settings: each tab's filters, what is open, the map camera and the
window placement. Saved in ``settings.json`` under ``view`` (``preferences.Settings.view``).
"""

from dataclasses import dataclass, field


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
