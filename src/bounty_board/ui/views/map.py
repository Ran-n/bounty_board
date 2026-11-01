#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.137488
Revised: 2026/11/01 17:05:17.062984

Map tab: upcoming tournaments (Regionals, Treasure Cups, Extra Grand Battles)
on a quiet basemap that follows the theme (Esri light or dark gray canvas, no
API key needed), plus home.

Pins have two levels of detail, picked by the camera zoom. Zoomed out
(below ``DETAIL_ZOOM``), every venue is a small location marker with its tip on
the venue (map_dots); venues on the same spot share one at the middle of their
real points, with a count badge, and tapping it zooms in on them. Zoomed in,
every venue is a pill: the country's flag and the city on top, the tournament
type under it, then the date and entry price; pills that would overlap merge
into one cluster pin (flags, how many places), and tapping it zooms in to fit
them. Events at the same venue share one pin either way. Tapping a venue's pin
opens a side panel with its events.
Type and region chips (remembered between runs) pick what is shown; the
Tournaments list's "Map" button focuses one event here, whatever the chips
say. Tile credits sit behind the ⓘ button in the corner, as the tile
licences require. Settings → Home location's Pick on map opens this tab in
picking mode: the next click on the map sets home, the base for distances and
store events. The "Store events" chip adds a pin per store near home (map_stores); the Stores
tab's "Map" button focuses one here, whatever the chip says.

Chips only swap pins and the camera stays put; focusing and "Show every pin"
move the existing camera. The map is only rebuilt for a theme change, since a
rebuild reloads every tile (and the window keeps the old camera anyway, so a
rebuilt map's initial camera is no way to move it).
"""

import datetime as dt
import logging
from collections.abc import Awaitable, Callable, Hashable
from dataclasses import dataclass

import flet as ft
import flet_map as fm

from bounty_board.application.board import RegionalView
from bounty_board.application.board_filters import RegionalFilter, filter_regionals, group_by_place
from bounty_board.application.services import AppServices
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.preferences import Settings
from bounty_board.i18n import format_date, label, t, tn
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import countdown, distance_label, maps_link, price_label, remembered
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.chip_filter import ChipFilter
from bounty_board.ui.views.event_bits import (
    going_button,
    going_line,
    picture_viewer,
    player_strip,
    price_badge,
    prize_table,
)
from bounty_board.ui.views.map_clusters import Spot, centre, centroid, cluster, fit_zoom, stack, text_width
from bounty_board.ui.views.map_dots import HEAD, compact_pin
from bounty_board.ui.views.map_stores import (
    STORE_PIN_BODY_HEIGHT,
    STORE_PIN_HEIGHT,
    StorePlace,
    store_panel,
    store_pin,
    store_pin_width,
    store_places,
)
from bounty_board.ui.views.phone_country import flag_picture
from bounty_board.ui.views.store_details import EventDetails
from bounty_board.ui.views.store_entry import EntryActions

logger = logging.getLogger("bounty_board.ui.views.map")

_ESRI = "https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/{}/MapServer/tile/{{z}}/{{y}}/{{x}}"
TILES = {
    False: (_ESRI.format("World_Light_Gray_Base"), _ESRI.format("World_Light_Gray_Reference")),
    True: (_ESRI.format("World_Dark_Gray_Base"), _ESRI.format("World_Dark_Gray_Reference")),
}
"""(base, place-name labels) per palette darkness."""
TILE_MAX_ZOOM = 16
ESRI_ATTRIBUTION = "Esri, HERE, Garmin and the GIS user community"
ESRI_TERMS = "https://www.esri.com/en-us/legal/terms/full-master-agreement"
OSM_COPYRIGHT = "https://www.openstreetmap.org/copyright"
USER_AGENT = "bounty_board"
EUROPE = fm.MapLatitudeLongitude(48.5, 9.0)
FOCUS_ZOOM = 11
DETAIL_ZOOM = 5
"""From this zoom up venues are labelled pills; below it they are compact location markers."""
DOT_TOOLTIP_LINES = 8
"""Most venues listed in a shared compact pin's tooltip; the rest are counted."""
PIN_WIDTH, PIN_HEIGHT = 150, 56
"""Marker box: as tall as the pill and its pointer, so the tip sits on the venue."""
PIN_BODY_HEIGHT = 46
"""How tall a tournament pin looks (pill and pointer): its footprint when pins are checked for overlap."""
PIN_FLAG_WIDTH = 12
CLUSTER_FLAGS = 3
"""Most country flags on a cluster pin."""
CLUSTER_WIDTH = 80
"""Room a two-line cluster pin needs; every pin counts as at least this wide, so a cluster in its lead's place fits."""
PILL_INSET = 13
"""Pill padding and border across both sides."""
FIT_PADDING, FIT_MAX_ZOOM = 64, 9
GUESS_VIEW = (1000, 560)
"""Map size assumed until the window reports the real one."""
MIN_ZOOM, MAX_ZOOM = 2, TILE_MAX_ZOOM + 2
PIN_TYPE_NAMES = {"Extra Grand Battle": "EGB"}
"""Shorter tournament type names where pin space is tight."""
PANEL_WIDTH = 360
_SHADOW = ft.BoxShadow(blur_radius=6, color=ft.Colors.with_opacity(0.35, ft.Colors.BLACK), offset=ft.Offset(0, 2))


@dataclass(frozen=True, slots=True)
class _Entry:
    """One venue as both levels see it: its cache key, where it points, its pill, and what shared pins show of it."""

    key: Hashable
    spot: Spot
    build: Callable[[], fm.Marker]
    name: str
    country: str
    day: dt.date | None
    events: int
    store: bool
    selected: bool
    role: str
    """Palette role of the pin's fill when not selected."""
    summary: str
    """One tooltip line for a compact pin: the place, what's on, the date."""
    tap: Callable[[], None]
    """Select the venue and open its panel."""


class MapView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._entry = EntryActions(page, services, self._refresh_and_update)
        self._details = EventDetails(page, services, self._refresh_and_update)
        saved = services.settings.current.view.map
        self._types = ChipFilter(saved.types, self._filters_changed)
        self._regions = ChipFilter(saved.regions, self._filters_changed, lambda r: label("region", r))
        self._places: list[list[RegionalView]] = []
        self._focus_id: int | None = None
        self._selected: int | None = saved.selected
        """ID of the first Regional at the pin whose panel is open."""
        self._loaded = False
        """Whether the pins were read: until then the open panels saved last time are kept as they were."""
        self._stores_chip = ft.Chip(
            label=t("map.store_events"),
            leading=ft.Icon(ft.Icons.STOREFRONT_OUTLINED),
            selected=saved.stores,
            on_select=lambda _: self._filters_changed(),
        )
        self._store_places: list[StorePlace] = []
        self._focus_store: int | None = None
        self._selected_store: int | None = saved.selected_store
        """TCG+ ID of the store whose panel is open."""
        self._move_pending = False
        """Move the camera to the focused event on the next refresh (when the map already exists)."""
        self._pin_cache = CardCache()
        self._prizes_open = set(saved.prizes_open)
        self._players_open = set(saved.players_open)
        self._camera_at: tuple[float, float, float] | None = (
            (saved.center_latitude, saved.center_longitude, saved.zoom)
            if None not in (saved.center_latitude, saved.center_longitude, saved.zoom)
            else None
        )
        """(latitude, longitude, zoom) the camera was left at: the next map is built there, not framed on every pin."""
        self._map: fm.Map | None = None
        self._markers = fm.MarkerLayer(markers=[])
        self._home_layer = fm.MarkerLayer(markers=[])
        self._picking_home = False
        """The next click on the map sets the home location."""
        self._cancel_pick = ft.TextButton(
            t("common.cancel"), icon=ft.Icons.CLOSE, visible=False, on_click=lambda _: self._stop_picking()
        )
        self._map_dark: bool | None = None
        self._zoom: float = FOCUS_ZOOM
        """Camera zoom the pins are clustered for."""
        self._view_size: tuple[float, float] = GUESS_VIEW
        """The map's size on screen, for framing pins."""
        self._status = ft.Text(size=12, color=tk.MUTED)
        self._holder = ft.Container(expand=True, border_radius=12, clip_behavior=ft.ClipBehavior.ANTI_ALIAS)
        self._panel = ft.Container(visible=False, width=PANEL_WIDTH)
        self._holder.left = self._holder.top = self._holder.right = self._holder.bottom = 0
        # The stage is the map's size; a size listener on the positioned holder itself blanks the map.
        stage = ft.Stack(
            [self._holder, ft.Container(self._camera_buttons(), right=12, top=12)],
            expand=True,
            on_size_change=self._on_resize,
        )
        self.control = ft.Column(
            [
                ft.Row([self._stores_chip], spacing=6),
                self._types.control,
                self._regions.control,
                ft.Row([self._status, self._cancel_pick], spacing=8),
                ft.Row([stage, self._panel], expand=True, spacing=12),
            ],
            expand=True,
            spacing=8,
        )

    # ------------------------------------------------------------ public

    def refresh(self) -> None:
        board = self._s.board
        views = board.regionals()
        self._loaded = True
        self._entry.refresh()
        self._types.set_options(board.tournament_types(views))
        self._regions.set_options(board.regions(views))
        types, regions = self._types.selected, self._regions.selected
        wanted = RegionalFilter(regions=regions, types=types)
        upcoming = filter_regionals(views, wanted, board.today()) if regions and types else []
        focused = next((v for v in views if v.id == self._focus_id), None)
        if focused is not None and focused not in upcoming:
            upcoming.append(focused)
        self._places = group_by_place(upcoming)
        stores_on = bool(self._stores_chip.selected)
        store_views = board.store_events() if stores_on or self._focus_store is not None else []
        self._store_places = [
            p
            for p in store_places(store_views, board.now(), self._focus_store)
            if stores_on or p[0].event.store_id == self._focus_store
        ]
        located = sum(len(p) for p in self._places)
        missing = len(upcoming) - located
        parts = [tn("map.located", located)]
        if missing:
            parts.append(tn("map.missing", missing))
        if stores_on:
            events = sum(len(p) for p in self._store_places)
            stores = tn("count.stores", len(self._store_places))
            parts.append(t("map.store_summary", events=tn("count.store_events", events), stores=stores))
        self._status.value, self._status.color = " · ".join(parts), tk.MUTED
        if self._picking_home:
            self._status.value, self._status.color = t("map.picking"), tk.color("info")
        self._cancel_pick.visible = self._picking_home
        if self._map is None or self._map_dark != themes.active().dark:
            self._holder.content = self._build_map()
            self._move_pending = False
        elif self._move_pending:
            self._move_pending = False
            self._move_to_focus()
        self._markers.markers, self._home_layer.markers = self._layers()
        self._render_panel()

    def focus(self, regional_id: int) -> None:
        """Centre on one tournament and open its panel the next time the tab is shown."""
        self._focus_id = self._selected = regional_id
        self._focus_store = self._selected_store = None
        self._move_pending = True

    def focus_store(self, store_id: int) -> None:
        """Centre on one store and open its panel the next time the tab is shown, even with store events hidden."""
        self._focus_store = self._selected_store = store_id
        self._focus_id = self._selected = None
        self._move_pending = True

    def save_into(self, s: Settings) -> None:
        s.view.map.regions, s.view.map.types = self._regions.saved, self._types.saved
        s.view.map.stores = bool(self._stores_chip.selected)
        f = s.view.map
        if self._camera_at is not None:
            f.center_latitude, f.center_longitude, f.zoom = self._camera_at
        f.selected, f.selected_store = self._selected, self._selected_store
        existing = [v.id for place in self._places for v in place] if self._loaded else None
        f.prizes_open = remembered(self._prizes_open, existing)
        f.players_open = remembered(self._players_open, existing)

    # --------------------------------------------------------------- map

    def _build_map(self) -> fm.Map:
        palette = themes.active()
        self._map_dark = palette.dark
        focus = self._focus_point()
        fit = None
        if focus is not None:
            center, zoom = focus, FOCUS_ZOOM
        elif self._camera_at is not None:  # where the user left it, not every pin framed again
            center, zoom = fm.MapLatitudeLongitude(*self._camera_at[:2]), self._camera_at[2]
        else:
            center, zoom = self._framing()
            points = self._all_points()
            if len(points) >= 2:
                # The window fits the camera exactly; the zoom above is a guess to cluster for until it reports.
                fit = fm.CameraFit(coordinates=points, padding=ft.Padding.all(FIT_PADDING), max_zoom=FIT_MAX_ZOOM)
        self._zoom = zoom
        base, labels = TILES[palette.dark]
        self._map = fm.Map(
            expand=True,
            bgcolor=palette.surface,
            initial_center=center,
            initial_zoom=zoom,
            initial_camera_fit=fit,
            min_zoom=MIN_ZOOM,
            max_zoom=MAX_ZOOM,
            on_tap=self._on_tap,
            on_position_change=self._on_move,
            layers=[
                fm.TileLayer(url_template=base, user_agent_package_name=USER_AGENT, max_native_zoom=TILE_MAX_ZOOM),
                fm.TileLayer(url_template=labels, user_agent_package_name=USER_AGENT, max_native_zoom=TILE_MAX_ZOOM),
                self._home_layer,
                self._markers,
                self._attribution(palette),
            ],
        )
        return self._map

    def _all_points(self) -> list[fm.MapLatitudeLongitude]:
        """Every pin on the map, home included."""
        home = self._s.settings.current.home
        points = [_coordinates(p[0]) for p in self._places] + [_store_coordinates(p) for p in self._store_places]
        if home.is_set:
            points.append(fm.MapLatitudeLongitude(home.latitude, home.longitude))
        return points

    def _framing(self) -> tuple[fm.MapLatitudeLongitude, float]:
        """(centre, zoom) that frames every pin, home included; with fewer than two, centre on what there is."""
        points = self._all_points()
        if len(points) < 2:
            return (points[0] if points else EUROPE), 4.5
        corners = [(p.latitude, p.longitude) for p in points]
        zoom = max(MIN_ZOOM, fit_zoom(corners, *self._view_size, FIT_PADDING, FIT_MAX_ZOOM))
        middle = centre([Spot(lat, lon, 0, 0) for lat, lon in corners], zoom)
        return fm.MapLatitudeLongitude(*middle), zoom

    def _attribution(self, palette: themes.Palette) -> fm.RichAttribution:
        style = ft.TextStyle(color=palette.fg, size=12)
        return fm.RichAttribution(
            attributions=[
                fm.TextSourceAttribution(ESRI_ATTRIBUTION, text_style=style, on_click=lambda _: self._open(ESRI_TERMS)),
                fm.TextSourceAttribution(
                    t("map.osm_contributors"), text_style=style, on_click=lambda _: self._open(OSM_COPYRIGHT)
                ),
            ],
            alignment=fm.AttributionAlignment.BOTTOM_RIGHT,
            popup_bgcolor=palette.surface,
            show_flutter_map_attribution=False,
        )

    def _camera(self, action: Callable[[fm.Map], Awaitable[None]], built: fm.Map | None = None) -> None:
        """Move the camera of ``built`` (the current map by default) without blocking the window.

        The window confirms a move once its animation ends; an animation overtaken by another move or by a drag
        never ends, so Flet gives up after a while. The camera has moved on by then, so that is only logged.
        """

        async def move() -> None:
            target = built or self._map
            if target is None:
                return
            try:
                await action(target)
            except RuntimeError as exc:
                logger.warning("map camera move not confirmed by the window: %s", exc)

        self._page.run_task(move)

    def _camera_buttons(self) -> ft.Container:
        return ft.Container(
            content=ft.Column(
                [
                    ft.IconButton(
                        ft.Icons.ADD, tooltip=t("map.zoom_in"), on_click=lambda _: self._camera(lambda m: m.zoom_in())
                    ),
                    ft.IconButton(
                        ft.Icons.REMOVE,
                        tooltip=t("map.zoom_out"),
                        on_click=lambda _: self._camera(lambda m: m.zoom_out()),
                    ),
                    ft.IconButton(ft.Icons.FIT_SCREEN, tooltip=t("map.show_all"), on_click=lambda _: self._fit_all()),
                ],
                spacing=0,
                tight=True,
            ),
            bgcolor=ft.Colors.SURFACE_CONTAINER_LOW,
            border_radius=10,
            border=ft.Border.all(1, ft.Colors.OUTLINE_VARIANT),
            shadow=ft.BoxShadow(blur_radius=8, color=ft.Colors.with_opacity(0.3, ft.Colors.BLACK)),
        )

    def _layers(self) -> tuple[list[fm.Marker], list[fm.Marker]]:
        """(venue pins, home layer) for the current zoom; zoomed out, home rides on top of the compact pins."""
        entries = self._entries()
        home = self._home_pin()
        if self._zoom < DETAIL_ZOOM:
            pins, under = self._dots(entries) + home, []
        else:
            pins, under = self._pills(entries), home
        self._pin_cache.done()
        return pins, under

    def _home_pin(self) -> list[fm.Marker]:
        home = self._s.settings.current.home
        if not home.is_set:
            return []
        palette = themes.active()
        key = ("home", home.label, home.latitude, home.longitude, palette)
        return [self._pin_cache.get(key, lambda: self._build_home_pin(palette))]

    def _build_home_pin(self, palette: themes.Palette) -> fm.Marker:
        home = self._s.settings.current.home
        return fm.Marker(
            content=ft.Container(
                content=ft.Icon(ft.Icons.HOME_ROUNDED, color=palette.on(palette.role("info")), size=16),
                bgcolor=palette.role("info"),
                border=ft.Border.all(2, palette.bg),
                border_radius=15,
                alignment=ft.Alignment.CENTER,
                tooltip=t("map.home", place=home.label),
                shadow=ft.BoxShadow(blur_radius=6, color=ft.Colors.with_opacity(0.35, ft.Colors.BLACK)),
            ),
            coordinates=fm.MapLatitudeLongitude(home.latitude, home.longitude),
            width=30,
            height=30,
        )

    def _pills(self, entries: list[_Entry]) -> list[fm.Marker]:
        """Labelled pins, overlapping ones merged; pins that look the same are reused, so a refresh sends less."""
        pins = []
        for group in cluster([e.spot for e in entries], self._zoom):
            members = [entries[i] for i in group]
            if len(members) == 1:
                pins.append(self._pin_cache.get(members[0].key, members[0].build))
            else:
                key = ("cluster", tuple(m.key for m in members))
                pins.append(self._pin_cache.get(key, lambda members=members: self._cluster_pin(members)))
        return pins

    def _dots(self, entries: list[_Entry]) -> list[fm.Marker]:
        """Compact pins, one per spot: later events first so the soonest sit on top, the selected one last."""
        groups = [[entries[i] for i in g] for g in stack([e.spot for e in entries], self._zoom, HEAD / 2)]
        groups.sort(key=lambda g: (any(m.selected for m in g), -_ordinal(g)))
        return [self._pin_cache.get(("dot", tuple(m.key for m in g)), lambda g=g: self._dot(g)) for g in groups]

    def _dot(self, members: list[_Entry]) -> fm.Marker:
        """One compact pin at the centroid of its venues; a tap opens a lone venue, or zooms in on shared ones."""
        palette, lead = themes.active(), members[0]
        selected = any(m.selected for m in members)
        lines = [m.summary for m in members[:DOT_TOOLTIP_LINES]]
        if len(members) > DOT_TOOLTIP_LINES:
            lines.append(tn("map.more", len(members) - DOT_TOOLTIP_LINES))
        spots = [m.spot for m in members]
        return compact_pin(
            coordinates=centroid(spots),
            fill=palette.fg if selected else palette.role(lead.role),
            glyph=ft.Icons.STOREFRONT if all(m.store for m in members) else ft.Icons.EMOJI_EVENTS,
            count=len(members),
            selected=selected,
            tooltip="\n".join(lines),
            on_tap=lead.tap if len(members) == 1 else lambda: self._open_cluster(spots, DETAIL_ZOOM),
        )

    def _entries(self) -> list[_Entry]:
        """Tournament pins (soonest first) then store pins: the order clusters pick their lead in."""
        theme = themes.active()
        entries = [
            _Entry(
                key=("event", tuple(place), self._is_selected(place), self._role(place[0]), theme),
                spot=Spot(
                    place[0].coordinates.latitude, place[0].coordinates.longitude, _pin_width(place), PIN_BODY_HEIGHT
                ),
                build=lambda place=place: self._pin(place),
                name=place[0].city.split(",")[0],
                country=place[0].country,
                day=place[0].span.start if place[0].span else None,
                events=len(place),
                store=False,
                selected=self._is_selected(place),
                role=self._role(place[0]),
                summary=_summary(place),
                tap=lambda first=place[0]: self._select(first.id),
            )
            for place in self._places
        ]
        for place in self._store_places:
            first, selected = place[0].event, place[0].event.store_id == self._selected_store
            where = first.coordinates
            entries.append(
                _Entry(
                    key=("store", place, selected, theme),
                    spot=Spot(where.latitude, where.longitude, _fit(store_pin_width(place)), STORE_PIN_BODY_HEIGHT),
                    build=lambda place=place, selected=selected: store_pin(place, selected, self._select_store),
                    name=first.store_name,
                    country="",
                    day=first.starts_at.date(),
                    events=len(place),
                    store=True,
                    selected=selected,
                    role="info",
                    summary=f"{first.store_name} · {format_date(first.starts_at, 'day_month').upper()}",
                    tap=lambda store_id=first.store_id: self._select_store(store_id),
                )
            )
        return entries

    def _cluster_pin(self, members: list[_Entry]) -> fm.Marker:
        """Pins that overlap at this zoom: their flags and how many places (the date in the tooltip); a tap zooms in."""
        palette, lead = themes.active(), members[0]
        if any(m.selected for m in members):
            fill = palette.fg
        else:
            fill = palette.role("info" if all(m.store for m in members) else "accent")
        ink = palette.on(fill)
        countries = list(dict.fromkeys(m.country for m in members if m.country))
        marks: list[ft.Control] = [f for c in countries[:CLUSTER_FLAGS] if (f := flag_picture(c, PIN_FLAG_WIDTH))]
        if len(countries) > CLUSTER_FLAGS:
            marks.append(ft.Text("…", size=10, weight=ft.FontWeight.BOLD, color=ink))
        if any(m.store for m in members):
            marks.append(ft.Icon(ft.Icons.STOREFRONT, size=11, color=ink))
        days = [m.day for m in members if m.day is not None]
        day = format_date(min(days), "day_month").upper() if days else t("map.tba")
        events = tn("count.events", sum(m.events for m in members))
        lines: list[ft.Control] = [ft.Row(marks, spacing=3, tight=True)] if marks else []
        lines.append(
            ft.Text(tn("count.places", len(members)), size=10, weight=ft.FontWeight.BOLD, color=ink, no_wrap=True)
        )
        content = _pointer(_pill(lines, fill), fill)
        names = list(dict.fromkeys(m.name for m in members))
        content.tooltip = "\n".join([*names, t("map.from_day", day=day, events=events)])
        spots = [m.spot for m in members]
        return fm.Marker(
            content=ft.GestureDetector(
                content=content, on_tap=lambda _: self._open_cluster(spots), mouse_cursor=ft.MouseCursor.CLICK
            ),
            coordinates=fm.MapLatitudeLongitude(lead.spot.latitude, lead.spot.longitude),
            width=lead.spot.width,
            height=STORE_PIN_HEIGHT if lead.store else PIN_HEIGHT,
            alignment=ft.Alignment.TOP_CENTER,
        )

    def _open_cluster(self, spots: list[Spot], floor: float = MIN_ZOOM) -> None:
        """Zoom in until the cluster's places fill the map (by a level at least, and to ``floor``), as map apps do."""
        built = self._map
        if built is None:
            return
        fitted = fit_zoom([(s.latitude, s.longitude) for s in spots], *self._view_size, FIT_PADDING, MAX_ZOOM)
        zoom = min(MAX_ZOOM, max(self._zoom + 1, fitted, floor))
        target = fm.MapLatitudeLongitude(*centre(spots, zoom))
        self._camera(lambda m: m.move_to(target, zoom), built)

    def _on_resize(self, e: ft.LayoutSizeChangeEvent) -> None:
        if e.width > 0 and e.height > 0:
            self._view_size = (e.width, e.height)

    def _on_move(self, e: fm.MapPositionChangeEvent) -> None:
        """Re-cluster as the zoom changes; the window only hears about it when pins merge, split or change level."""
        centre_now = e.camera.center
        self._camera_at = (centre_now.latitude, centre_now.longitude, e.camera.zoom)
        if e.camera.zoom == self._zoom:
            return
        self._zoom = e.camera.zoom
        pins, home = self._layers()
        if _same(pins, self._markers.markers) and _same(home, self._home_layer.markers):
            return
        self._markers.markers, self._home_layer.markers = pins, home
        self._page.update()

    def _focus_point(self) -> fm.MapLatitudeLongitude | None:
        """Where the focused tournament or store is, if it is on the map."""
        event = next((p[0] for p in self._places if any(v.id == self._focus_id for v in p)), None)
        if event is not None:
            return _coordinates(event)
        store = next((p for p in self._store_places if p[0].event.store_id == self._focus_store), None)
        return _store_coordinates(store) if store is not None else None

    def _move_to_focus(self) -> None:
        target, built = self._focus_point(), self._map
        if target is None or built is None:
            return
        self._camera(lambda m: m.move_to(target, FOCUS_ZOOM), built)

    def _pin(self, place: list[RegionalView]) -> fm.Marker:
        palette = themes.active()
        first = place[0]
        fill = palette.fg if self._is_selected(place) else palette.role(self._role(first))
        tooltip = "\n".join(f"{v.tournament} · {v.city} · {v.regional.date_text}" for v in place)
        content = self._label(place, fill)
        content.tooltip = tooltip
        return fm.Marker(
            content=ft.GestureDetector(
                content=content, on_tap=lambda _: self._select(first.id), mouse_cursor=ft.MouseCursor.CLICK
            ),
            coordinates=_coordinates(first),
            width=PIN_WIDTH,
            height=PIN_HEIGHT,
            alignment=ft.Alignment.TOP_CENTER,
        )

    def _label(self, place: list[RegionalView], fill: str) -> ft.Column:
        """A pill pointing at the venue: flag and city, then the type(s), then date and price (or the event count)."""
        ink = themes.active().on(fill)
        town, kinds, when = _pin_lines(place)
        flag = flag_picture(place[0].country, PIN_FLAG_WIDTH)
        city = ft.Text(town, size=10, weight=ft.FontWeight.BOLD, color=ink, no_wrap=True)
        lines: list[ft.Control] = [
            ft.Row([flag, city] if flag else [city], spacing=4, tight=True),
            ft.Text(kinds, size=8.5, weight=ft.FontWeight.W_600, color=ink, no_wrap=True),
            ft.Text(when, size=8.5, color=ink, no_wrap=True),
        ]
        return _pointer(_pill(lines, fill), fill)

    def _role(self, v: RegionalView) -> str:
        today, remind = self._s.board.today(), self._s.settings.current.remind_days_before
        days = v.days_until(today)
        if v.is_past(today):
            return "removed"
        return "soon" if days is not None and days <= remind else "accent"

    def _is_selected(self, place: list[RegionalView]) -> bool:
        return self._selected is not None and any(v.id == self._selected for v in place)

    # -------------------------------------------------------------- home

    def start_picking(self) -> None:
        """The next click on the map sets home. Only sets state, like ``focus``: the tab refreshes when shown."""
        self._picking_home = True
        logger.info("home pick on the map started")

    def _stop_picking(self) -> None:
        self._picking_home = False
        logger.info("home pick on the map ended")
        self._refresh_and_update()

    def _on_tap(self, e: fm.MapTapEvent) -> None:
        if not self._picking_home:
            return
        point = Coordinates(e.coordinates.latitude, e.coordinates.longitude)
        self._s.geocoding.set_home_at(point)
        self._stop_picking()
        self._s.scheduler.trigger_check()  # search store events around the new home now
        tk.show_message(self._page, t("map.home_set"))

    # ------------------------------------------------------------- panel

    def _render_panel(self) -> None:
        store = next((p for p in self._store_places if p[0].event.store_id == self._selected_store), None)
        if store is not None:
            self._details.load_open(v.event.id for v in store)
            body = store_panel(
                store,
                self._s.board.now(),
                self._s.board.today(),
                self._entry,
                self._details,
                self._open,
                self._toggle_favourite,
                lambda: self._select_store(None),
            )
            self._show_panel(body)
            return
        self._selected_store = None
        place = next((p for p in self._places if any(v.id == self._selected for v in p)), None)
        if place is None:
            self._selected = None
            self._panel.visible = False
            return
        today = self._s.board.today()
        header = ft.Row([
            ft.Text(place[0].city, size=17, weight=ft.FontWeight.W_600, expand=True),
            ft.IconButton(ft.Icons.CLOSE, tooltip=t("common.close"), on_click=lambda _: self._select(None)),
        ])
        body: list[ft.Control] = [header]
        for v in place:
            body += [ft.Divider(height=1), *self._event_block(v, today)]
        self._show_panel(body)

    def _show_panel(self, body: list[ft.Control]) -> None:
        self._panel.content = ft.Column(body, spacing=6, scroll=ft.ScrollMode.AUTO)
        self._panel.bgcolor = ft.Colors.SURFACE_CONTAINER_LOW
        self._panel.border = ft.Border.all(1, ft.Colors.OUTLINE_VARIANT)
        self._panel.border_radius = 12
        self._panel.padding = 14
        self._panel.visible = True

    def _event_block(self, v: RegionalView, today: dt.date) -> list[ft.Control]:
        r = v.regional
        badges = [b for b in (price_badge(v.price),) if b is not None]
        badges += [tk.badge(x) for x in (countdown(v.days_until(today)), distance_label(v.distance_km)) if x]
        prizes_open = v.id in self._prizes_open
        block: list[ft.Control] = [
            ft.Row([tk.tag(v.tournament.upper(), t("badge.tournament_type"))]),
            ft.Text(f"{r.date_text} · {label('region', r.region)}", size=14, weight=ft.FontWeight.W_600),
            ft.Text(r.organizer, size=13, color=tk.MUTED),
            ft.Text(r.venue, size=12, color=tk.MUTED, selectable=True),
        ]
        if badges:
            block.append(ft.Row(badges, spacing=6, wrap=True))
        players = self._s.players.all()
        going = going_line(players, v.going)
        if going is not None:
            block.append(going)
        players_open = v.id in self._players_open
        block += [
            ft.FilledButton(
                t("card.register"),
                icon=ft.Icons.OPEN_IN_NEW,
                tooltip=t("card.register_tip"),
                on_click=lambda _: self._register(v),
            ),
            ft.Row(
                [
                    going_button(players_open, lambda: self._show_players(v.id, not players_open)),
                    ft.TextButton(
                        t("card.hide_prizes") if prizes_open else t("card.prizes"),
                        icon=ft.Icons.EMOJI_EVENTS_OUTLINED,
                        on_click=lambda _: self._toggle_prizes(v.id),
                    ),
                    ft.TextButton(
                        t("card.directions"),
                        icon=ft.Icons.DIRECTIONS,
                        on_click=lambda _: self._open(maps_link(r.venue)),
                    ),
                    ft.TextButton(t("card.event_page"), icon=ft.Icons.LINK, on_click=lambda _: self._open(r.page_url)),
                ],
                spacing=0,
                wrap=True,
            ),
        ]
        if players_open:
            block.append(
                player_strip(
                    players,
                    v.going,
                    lambda pid, on: self._set_going(v.id, pid, on),
                    lambda value, what: tk.copy_to_clipboard(self._page, value, what),
                    lambda: self._show_players(v.id, False),
                )
            )
        if prizes_open:
            block.append(
                prize_table(
                    v.prizes,
                    v.prize_pictures,
                    picture_viewer(self._page, self._s.browsers, self._s.pictures.image),
                    self._s.pictures.image,
                )
            )
        return block

    # ----------------------------------------------------------- actions

    def _register(self, v: RegionalView) -> None:
        self._open(v.regional.link)
        self._show_players(v.id, True)

    def _set_going(self, regional_id: int, player_id: int, going: bool) -> None:
        self._s.players.set_going(regional_id, player_id, going)
        self._refresh_and_update()

    def _show_players(self, regional_id: int, show: bool) -> None:
        if show:
            self._players_open.add(regional_id)
        else:
            self._players_open.discard(regional_id)
        self._s.settings.update(self.save_into)
        self._render_panel()
        self._page.update()

    def _filters_changed(self) -> None:
        """Chips only change the pins; the camera stays where it is (rebuilding the map reloads every tile)."""
        self._focus_id = self._focus_store = None
        self._s.settings.update(self.save_into)
        self._refresh_and_update()

    def _select(self, regional_id: int | None) -> None:
        self._selected, self._selected_store = regional_id, None
        self._s.settings.update(self.save_into)
        self._refresh_and_update()

    def _select_store(self, store_id: int | None) -> None:
        self._selected_store, self._selected = store_id, None
        self._s.settings.update(self.save_into)
        self._refresh_and_update()

    def _toggle_favourite(self, store_id: int) -> None:
        self._s.stores.toggle_favourite(store_id)
        self._refresh_and_update()

    def _toggle_prizes(self, regional_id: int) -> None:
        self._prizes_open ^= {regional_id}
        self._s.settings.update(self.save_into)
        self._render_panel()
        self._page.update()

    def _fit_all(self) -> None:
        """Move the camera to frame every pin; the window ignores a rebuilt map's initial camera, so it has to move."""
        self._focus_id = self._focus_store = None
        self._move_pending = False
        self._refresh_and_update()
        built = self._map
        if built is None:
            return
        target, zoom = self._framing()
        self._camera(lambda m: m.move_to(target, zoom), built)

    def _open(self, url: str) -> None:
        tk.open_url(self._page, self._s.browsers, url)

    def _refresh_and_update(self) -> None:
        self.refresh()
        self._page.update()


def _coordinates(v: RegionalView) -> fm.MapLatitudeLongitude:
    return fm.MapLatitudeLongitude(v.coordinates.latitude, v.coordinates.longitude)


def _store_coordinates(place: StorePlace) -> fm.MapLatitudeLongitude:
    where = place[0].event.coordinates
    return fm.MapLatitudeLongitude(where.latitude, where.longitude)


def _pin_lines(place: list[RegionalView]) -> tuple[str, str, str]:
    """A tournament pin's text: the city, the type(s), then date and price (or the event count)."""
    first = place[0]
    day = format_date(first.span.start, "day_month").upper() if first.span else t("map.tba")
    kinds = " + ".join(dict.fromkeys(PIN_TYPE_NAMES.get(v.tournament, v.tournament) for v in place))
    if len(place) > 1:
        when = t("map.from_day", day=day, events=tn("count.events", len(place)))
    else:
        price = price_label(first.price)
        when = f"{day} · {price}" if price else day
    return first.city.split(",")[0], kinds, when


def _summary(place: list[RegionalView]) -> str:
    """A compact pin's tooltip line for a tournament venue: city, type(s), date."""
    town, kinds, _ = _pin_lines(place)
    first = place[0]
    day = format_date(first.span.start, "day_month").upper() if first.span else t("map.tba")
    return f"{town} · {kinds} · {day}"


def _ordinal(members: list[_Entry]) -> int:
    """The soonest day among a pin's venues as a number; undated venues count as the latest."""
    days = [m.day.toordinal() for m in members if m.day is not None]
    return min(days) if days else dt.date.max.toordinal()


def _same(a: list[fm.Marker], b: list[fm.Marker]) -> bool:
    """The same marker objects in the same order: nothing to send to the window."""
    return len(a) == len(b) and all(x is y for x, y in zip(a, b, strict=True))


def _pin_width(place: list[RegionalView]) -> float:
    """How wide a tournament pin is drawn, estimated from its text."""
    town, kinds, when = _pin_lines(place)
    flag = PIN_FLAG_WIDTH + 4 if place[0].country else 0
    return _fit(max(flag + text_width(town, 10, bold=True), text_width(kinds, 8.5, bold=True), text_width(when, 8.5)))


def _fit(text: float) -> float:
    """A pin's footprint for clustering: its text plus the pill inset, never under a cluster pin nor over the marker."""
    return min(PIN_WIDTH, max(CLUSTER_WIDTH, text + PILL_INSET))


def _pill(lines: list[ft.Control], fill: str) -> ft.Container:
    """A tournament or cluster pin's body: centred lines on the pin colour."""
    return ft.Container(
        content=ft.Column(lines, spacing=0, tight=True, horizontal_alignment=ft.CrossAxisAlignment.CENTER),
        bgcolor=fill,
        border=ft.Border.all(1.5, themes.active().bg),
        border_radius=7,
        padding=ft.Padding.symmetric(horizontal=5, vertical=1),
        shadow=_SHADOW,
    )


def _pointer(pill: ft.Container, fill: str) -> ft.Column:
    """The pill over a small arrow whose tip sits on the venue."""
    return ft.Column(
        [pill, ft.Icon(ft.Icons.ARROW_DROP_DOWN, color=fill, size=16, offset=ft.Offset(0, -0.45))],
        spacing=0,
        tight=True,
        horizontal_alignment=ft.CrossAxisAlignment.CENTER,
    )
