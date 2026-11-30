#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.137488
Revised: 2026/11/15 21:50:47.357369

Map tab: upcoming tournaments (Regionals, Treasure Cups, Extra Grand Battles)
on a quiet basemap that follows the theme (Esri light or dark gray canvas, no
API key needed), plus home.

Every venue is the same pin at every zoom (map_dots): a dot on the venue,
coloured by how soon its events are, with a one-line label beside it ("Porto ·
10 OCT", "+N" when it stands for more events); the tooltip has the type, price
and every venue it stands for. A label goes left of its dot where the right
would cover another dot or label, and is left off where neither side is free,
the selected pin's and the soonest ones placed first (map_clusters), so no
venue is ever hidden behind a cluster. Venues whose dots would sit on each
other share one at the middle of their real points, and tapping it zooms in on
them. Events at the same venue share one pin. Tapping a venue's pin opens a
side panel with its events.
Type and region chips (remembered between runs) pick what is shown; the
Tournaments list's "Map" button focuses one event here, whatever the chips
say. Tile credits sit behind the ⓘ button in the corner, as the tile
licences require. Settings → Home location's Pick on map opens this tab in
picking mode: the next click on the map sets home, the base for distances and
store events. The "Store events" chip adds a pin per store near home (map_stores); the Stores
tab's "Map" button focuses one here, whatever the chip says.

Chips only swap pins and the camera stays put; focusing and "Show every pin"
move the existing camera. The map is only rebuilt when the palette changes (its background and credits colours come
from it), since a
rebuild reloads every tile (and the window keeps the old camera anyway, so a
rebuilt map's initial camera is no way to move it).
"""

import datetime as dt
import logging
from collections.abc import Awaitable, Callable, Hashable
from dataclasses import dataclass

import flet as ft
import flet_map as fm

from bounty_board.application.board import RegionalView, StoreEventView
from bounty_board.application.board_filters import RegionalFilter, filter_regionals, group_by_place
from bounty_board.application.failures import os_failure_text
from bounty_board.application.services import AppServices
from bounty_board.domain.geo import Coordinates
from bounty_board.domain.players import Player
from bounty_board.domain.preferences import Settings
from bounty_board.domain.view_state import MapFilters
from bounty_board.i18n import format_date, label, t, tn
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import listed_and, maps_link, price_label, remembered
from bounty_board.ui.loader import ViewLoader
from bounty_board.ui.picture_stage import EnlargedPicture, Enlarging
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.chip_filter import ChipFilter
from bounty_board.ui.views.event_bits import (
    countdown_badge,
    distance_badge,
    event_page_button,
    going_button,
    going_line,
    price_badge,
    prize_table,
    prizes_button,
)
from bounty_board.ui.views.map_clusters import (
    Side,
    Spot,
    centre,
    centroid,
    fit_zoom,
    place_labels,
    stack,
    view_box,
)
from bounty_board.ui.views.map_dots import DOT, LABEL_GAP, LABEL_HEIGHT, dot_size, label_width, venue_pin
from bounty_board.ui.views.map_stores import StorePlace, store_label, store_panel, store_places, store_summary
from bounty_board.ui.views.store_bits import toggle_favourite_store
from bounty_board.ui.views.store_details import EventDetails
from bounty_board.ui.views.store_entry import EntryActions, EntryPlayers, read_entry_players
from bounty_board.ui.views.tournament_panels import TournamentPanels, players_strip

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
TOOLTIP_LINES = 8
"""Most venues listed in a shared pin's tooltip; the rest are counted."""
HOME_SIZE = 30
"""The home pin's diameter."""
HOME_ICON = 18
"""The middle of the home pin, its house icon: labels may cross the ring around it but keep clear of this."""
FIT_PADDING, FIT_MAX_ZOOM = 64, 9
GUESS_VIEW = (1000, 560)
"""Map size assumed until the window reports the real one."""
MIN_ZOOM, MAX_ZOOM = 2, TILE_MAX_ZOOM + 2
PIN_TYPE_NAMES = {"Extra Grand Battle": "EGB"}
"""Shorter tournament type names where pin space is tight."""
PANEL_WIDTH = 360


@dataclass(frozen=True)
class _MapData:
    """What the tab reads from the database: the tournaments, the store events (``None`` when they were not asked
    for: the chip is off and no store is focused), the saved players and who is signed in to TCG+."""

    views: list[RegionalView]
    store_views: list[StoreEventView] | None
    players: list[Player]
    entry: EntryPlayers


@dataclass(frozen=True, slots=True)
class _Entry:
    """One venue: its cache key, where it is, its label and tooltip line, and how its pin looks and acts."""

    key: int
    """Short stand-in for everything the pin shows (the same number for the same content), cheap to hash."""
    ident: tuple[str, int]
    """Which venue: ("event", first Regional's ID) or ("store", TCG+ store ID); stable across selections."""
    latitude: float
    longitude: float
    label: str
    """The pin's one line: the place and its next day."""
    day: dt.date | None
    events: int
    store: bool
    selected: bool
    role: str
    """Palette role of the pin's fill when not selected."""
    summary: str
    """One tooltip line: the place, what's on, the date."""
    tap: Callable[[], None]
    """Select the venue and open its panel."""


class MapView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._entry = EntryActions(page, services, self._render_and_update, self.refresh)
        self._details = EventDetails(page, services, self._render_and_update)
        self._loader = ViewLoader(page, "the map", self._read, self._show)
        saved = services.settings.current.view.map
        self._types = ChipFilter(saved.types, self._filters_changed)
        self._regions = ChipFilter(saved.regions, self._filters_changed, lambda r: label("region", r))
        self._views: list[RegionalView] = []
        """Every tracked Regional as last read, whatever the chips say."""
        self._players: list[Player] = []
        """The saved players as last read (the strips and the going lines of the venue panels)."""
        self._store_views: list[StoreEventView] | None = None
        """Store events as last read; ``None`` while no read was needed (store events hidden, none focused)."""
        self._places: list[list[RegionalView]] = []
        self._entries_cache: list[_Entry] | None = None
        self._entry_tokens: dict[Hashable, int] = {}
        self._token_count = 0
        self._entries_theme: themes.Palette | None = None
        shared = [("event", i) for i in saved.shared_events] + [("store", i) for i in saved.shared_stores]
        self._chooser: list[tuple[str, int]] | None = shared or None
        """Venues of a shared pin that zooming cannot split, listed in the panel to pick one."""
        self._tiles_down = False
        """The basemap failed to load (offline?): said once, until the map is rebuilt."""
        self._focus_id: int | None = None
        self._selected: int | None = saved.selected
        """ID of the first Regional at the pin whose panel is open."""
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
        self._pin_cache: CardCache[fm.Marker] = CardCache()
        self._panels = TournamentPanels(
            page, services, set(saved.prizes_open), set(saved.players_open), self._redraw_panel, self.refresh
        )
        self._enlarged = EnlargedPicture(self._redraw_panel)
        self._pictures = Enlarging(page, services.browsers, services.pictures.image, self._enlarged)
        self._camera_at: tuple[float, float, float] | None = _saved_camera(saved)
        """(latitude, longitude, zoom) the camera was left at: the next map is built there, not framed on every pin."""
        self._map: fm.Map | None = None
        self._markers = fm.MarkerLayer(markers=[])
        self._home_layer = fm.MarkerLayer(markers=[])
        self._picking_home = False
        """The next click on the map sets the home location."""
        self._cancel_pick = ft.TextButton(
            t("common.cancel"), icon=ft.Icons.CLOSE, visible=False, on_click=lambda _: self._stop_picking()
        )
        self._map_palette: themes.Palette | None = None
        self._zoom: float = FOCUS_ZOOM
        """Camera zoom the pins are clustered for."""
        self._view_size: tuple[float, float] = GUESS_VIEW
        """The map's size on screen, for framing pins."""
        self._status = ft.Text(t("common.loading"), size=12, color=tk.MUTED)
        self._tiles_note = ft.Text(t("map.tiles_unavailable"), size=12, color=tk.MUTED, visible=False)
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
                ft.Row([self._status, self._tiles_note, self._cancel_pick], spacing=8),
                ft.Row([stage, self._panel], expand=True, spacing=12),
            ],
            expand=True,
            spacing=8,
        )

    # ------------------------------------------------------------ public

    def refresh(self) -> None:
        """Read the tournaments, the store events (when shown or focused) and who is signed in, on a worker; the map
        keeps what it shows until they arrive."""
        self._request()

    def _request(self) -> None:
        self._loader.request(self._stores_wanted())

    def _stores_wanted(self) -> bool:
        return bool(self._stores_chip.selected) or self._focus_store is not None

    def _read(self, stores_wanted: bool) -> _MapData:
        board = self._s.board
        store_views = board.store_events() if stores_wanted else None
        return _MapData(board.regionals(), store_views, self._s.players.all(), read_entry_players(self._s))

    def _show(self, data: _MapData) -> None:
        self._views, self._store_views, self._players = data.views, data.store_views, data.players
        self._entry.apply(data.entry)
        board = self._s.board
        self._types.set_options(board.tournament_types(self._views))
        self._regions.set_options(board.regions(self._views))
        self._render()
        self._page.update()

    def _render(self) -> None:
        """Lay the map and panel out from the data last read: a selection, chip or cancel needs no new read."""
        if not self._loader.loaded:  # the loading state stays until the first read is shown
            return
        board, views = self._s.board, self._views
        types, regions = self._types.selected, self._regions.selected
        wanted = RegionalFilter(regions=regions, types=types)
        upcoming = filter_regionals(views, wanted, board.today()) if regions and types else []
        focused = next((v for v in views if v.id == self._focus_id), None)
        if focused is not None and focused not in upcoming:
            upcoming.append(focused)
        self._places = group_by_place(upcoming)
        stores_on = bool(self._stores_chip.selected)
        if self._store_views is None and self._stores_wanted():
            self._request()  # drawn with the store events, once they are read (they are not yet, so none for now)
        store_views = self._store_views or []
        self._entries_cache = None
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
        if self._map is None or self._map_palette != themes.active():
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
        chooser = self._chooser or []
        f.shared_events = [i for kind, i in chooser if kind == "event"]
        f.shared_stores = [i for kind, i in chooser if kind == "store"]
        existing = [v.id for v in self._views] if self._loader.loaded else None
        f.prizes_open = remembered(self._panels.prizes, existing)
        f.players_open = remembered(self._panels.players, existing)

    # --------------------------------------------------------------- map

    def _build_map(self) -> fm.Map:
        palette = themes.active()
        self._map_palette = palette
        focus = self._focus_point()
        fit = None
        if focus is not None:
            center, zoom = focus, FOCUS_ZOOM
            self._note_camera(focus.latitude, focus.longitude, zoom)
        elif self._camera_at is not None:  # where the user left it, not every pin framed again
            center, zoom = fm.MapLatitudeLongitude(*self._camera_at[:2]), self._camera_at[2]
        else:
            center, zoom = self._framing()
            points = self._all_points()
            if len(points) >= 2:
                # The window fits the camera exactly; the zoom above is a guess to cluster for until it reports.
                fit = fm.CameraFit(coordinates=points, padding=ft.Padding.all(FIT_PADDING), max_zoom=FIT_MAX_ZOOM)
        self._zoom = zoom
        self._tiles_down, self._tiles_note.visible = False, False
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
                self._tile_layer(base),
                self._tile_layer(labels),
                self._home_layer,
                self._markers,
                self._attribution(palette),
            ],
        )
        return self._map

    def _tile_layer(self, url: str) -> fm.TileLayer:
        return fm.TileLayer(
            url_template=url,
            user_agent_package_name=USER_AGENT,
            max_native_zoom=TILE_MAX_ZOOM,
            on_image_error=lambda _=None: self._on_tile_error(),
        )

    def _on_tile_error(self) -> None:
        """A tile failed to load: say so once (every tile of an offline map fails), not per tile."""
        if self._tiles_down:
            return
        self._tiles_down = True
        logger.warning("map tiles failed to load; the basemap stays blank (offline?)")
        self._tiles_note.visible = True
        self._page.update()

    def _all_points(self) -> list[fm.MapLatitudeLongitude]:
        """Every pin on the map, home included."""
        point = self._s.settings.current.home.point
        points = [_coordinates(p[0]) for p in self._places] + [_store_coordinates(p) for p in self._store_places]
        if point is not None:
            points.append(fm.MapLatitudeLongitude(point[0], point[1]))
        return points

    def _framing(self) -> tuple[fm.MapLatitudeLongitude, float]:
        """(centre, zoom) that frames every pin, home included; with fewer than two, centre on what there is."""
        points = self._all_points()
        if len(points) < 2:
            return (points[0] if points else EUROPE), 4.5
        corners = [(p.latitude, p.longitude) for p in points]
        zoom = max(MIN_ZOOM, fit_zoom(corners, *self._view_size, FIT_PADDING, FIT_MAX_ZOOM))
        middle = centre([Spot(lat, lon, 0, 0) for lat, lon in corners])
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
        """(venue pins, home layer) for the current zoom: venues on one spot share a pin, labels only where they fit.

        Pins are drawn least important first, so the selected one and then the soonest sit on top.
        """
        entries = self._entries()
        spots = [Spot(e.latitude, e.longitude, 0, 0) for e in entries]
        groups = [_soonest_first([entries[i] for i in g]) for g in stack(spots, self._zoom, DOT)]
        groups.sort(key=lambda g: (not any(m.selected for m in g), _ordinal(g)))
        labels = [_group_label(g) for g in groups]
        centres = [centroid([Spot(m.latitude, m.longitude, 0, 0) for m in g]) for g in groups]
        point = self._s.settings.current.home.point
        blocks = [(point[0], point[1], HOME_ICON)] if point is not None else []
        view = view_box(*self._camera_at[:2], self._zoom, *self._view_size) if self._camera_at else None
        sides = place_labels(
            [Spot(*c, label_width(text), LABEL_HEIGHT) for c, text in zip(centres, labels, strict=True)],
            self._zoom,
            DOT,
            LABEL_GAP,
            blocks,
            view,
            [dot_size(any(m.selected for m in g)) for g in groups],
        )
        pins = [
            self._pin_cache.get(
                ("pin", tuple(m.key for m in g), text, side),
                lambda g=g, at=at, text=text, side=side: self._pin(g, at, text if side else None, side or "right"),
            )
            for g, at, text, side in zip(groups, centres, labels, sides, strict=True)
        ]
        home_pin = self._home_pin()
        self._pin_cache.done()
        return pins[::-1], home_pin

    def _home_pin(self) -> list[fm.Marker]:
        home = self._s.settings.current.home
        point = home.point
        if point is None:
            return []
        palette = themes.active()
        key = ("home", home.label, home.latitude, home.longitude, palette)
        return [self._pin_cache.get(key, lambda: self._build_home_pin(palette, point))]

    def _build_home_pin(self, palette: themes.Palette, point: tuple[float, float]) -> fm.Marker:
        home = self._s.settings.current.home
        return fm.Marker(
            content=ft.Container(
                content=ft.Icon(ft.Icons.HOME_ROUNDED, color=palette.on(palette.role("info")), size=16),
                bgcolor=palette.role("info"),
                border=ft.Border.all(2, palette.bg),
                border_radius=HOME_SIZE / 2,
                alignment=ft.Alignment.CENTER,
                tooltip=t("map.home", place=home.label),
                shadow=ft.BoxShadow(blur_radius=6, color=ft.Colors.with_opacity(0.35, ft.Colors.BLACK)),
            ),
            coordinates=fm.MapLatitudeLongitude(point[0], point[1]),
            width=HOME_SIZE,
            height=HOME_SIZE,
        )

    def _pin(self, members: list[_Entry], at: tuple[float, float], label: str | None, side: Side) -> fm.Marker:
        """The pin of a venue, or of venues sharing a spot: a tap opens a lone venue, or zooms in on shared ones."""
        palette, lead = themes.active(), members[0]
        selected = any(m.selected for m in members)
        lines = [m.summary for m in members[:TOOLTIP_LINES]]
        if len(members) > TOOLTIP_LINES:
            lines.append(tn("map.more", len(members) - TOOLTIP_LINES))
        spots = [Spot(m.latitude, m.longitude, 0, 0) for m in members]
        return venue_pin(
            coordinates=at,
            fill=palette.fg if selected else palette.role(lead.role),
            glyph=ft.Icons.STOREFRONT if all(m.store for m in members) else ft.Icons.EMOJI_EVENTS,
            selected=selected,
            label=label,
            label_side=side,
            tooltip="\n".join(lines),
            on_tap=lead.tap if len(members) == 1 else lambda: self._open_cluster(spots, members),
        )

    def _entries(self) -> list[_Entry]:
        """Every venue on the map: tournament places, then stores."""
        theme = themes.active()
        if self._entries_cache is not None and self._entries_theme == theme:
            return self._entries_cache
        old, self._entry_tokens = self._entry_tokens, {}

        def token(key: Hashable) -> int:
            """The same number for the same content, a new one for new content (so pin cache keys stay cheap)."""
            if key not in self._entry_tokens:
                self._entry_tokens[key] = old[key] if key in old else self._next_token()
            return self._entry_tokens[key]

        entries = [
            _Entry(
                key=token(("event", tuple(place), self._is_selected(place), self._role(place[0]), theme)),
                ident=("event", place[0].id),
                latitude=_located(place[0].coordinates).latitude,
                longitude=_located(place[0].coordinates).longitude,
                label=f"{_town(place[0])} · {_day(place[0])}",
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
            entries.append(
                _Entry(
                    key=token(("store", place, selected, theme)),
                    ident=("store", first.store_id),
                    latitude=_located(first.coordinates).latitude,
                    longitude=_located(first.coordinates).longitude,
                    label=store_label(place),
                    day=first.starts_at.date(),
                    events=len(place),
                    store=True,
                    selected=selected,
                    role="info",
                    summary=store_summary(place),
                    tap=lambda store_id=first.store_id: self._select_store(store_id),
                )
            )
        self._entries_cache, self._entries_theme = entries, theme
        return entries

    def _next_token(self) -> int:
        self._token_count += 1
        return self._token_count

    def _open_cluster(self, spots: list[Spot], members: list[_Entry]) -> None:
        """Zoom in until a shared pin's venues fill the map (by a level at least), as map apps do; where zooming
        cannot pull them apart (one spot, or the closest zoom already), list them in the side panel instead."""
        built = self._map
        if built is None:
            return
        if self._zoom >= MAX_ZOOM or len(stack(spots, MAX_ZOOM, DOT)) < 2:
            self._chooser = [m.ident for m in members]
            self._render_panel()
            self._page.update()
            return
        fitted = fit_zoom([(s.latitude, s.longitude) for s in spots], *self._view_size, FIT_PADDING, MAX_ZOOM)
        zoom = min(MAX_ZOOM, max(self._zoom + 1, fitted))
        target = fm.MapLatitudeLongitude(*centre(spots))
        self._note_camera(target.latitude, target.longitude, zoom)
        self._relay()
        self._camera(lambda m: m.move_to(target, zoom), built)

    def _on_resize(self, e: ft.LayoutSizeChangeEvent) -> None:
        if e.width > 0 and e.height > 0:
            self._view_size = (e.width, e.height)

    def _on_move(self, e: fm.MapPositionChangeEvent) -> None:
        """Re-lay the pins as the camera moves; the window only hears about it when pins merge or split, or labels
        come, go or change sides (near the map's edges they turn inwards)."""
        centre_now = e.camera.center
        self._note_camera(centre_now.latitude, centre_now.longitude, e.camera.zoom)
        self._relay()

    def _note_camera(self, latitude: float, longitude: float, zoom: float) -> None:
        """Remember where the camera is (or is being sent): labels are clipped to what it shows, and it is saved."""
        self._camera_at = (latitude, longitude, zoom)
        self._zoom = zoom

    def _relay(self) -> None:
        """Lay the pins out again for the camera; the window only hears of it if something changed."""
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
        self._note_camera(target.latitude, target.longitude, FOCUS_ZOOM)
        self._camera(lambda m: m.move_to(target, FOCUS_ZOOM), built)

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
        self._render_and_update()

    def _on_tap(self, e: fm.MapTapEvent) -> None:
        if not self._picking_home:
            return
        point = Coordinates(e.coordinates.latitude, e.coordinates.longitude)
        try:
            self._s.geocoding.set_home_at(point)
        except OSError as ex:
            logger.error("setting home from the map failed: %s", ex)
            tk.show_message(self._page, t("settings.save_error", error=os_failure_text(ex)), error=True)
            return
        finally:
            self._stop_picking()
        if self._s.settings.current.stores.enabled:
            self._s.scheduler.trigger_stores_check()  # search store events around the new home now
        tk.show_message(self._page, t("map.home_set"))

    # ------------------------------------------------------------- panel

    def _render_chooser(self) -> bool:
        """Show the venues of a shared pin that can't be split by zooming, each opening its own panel; whether
        there are still two or more of them to choose from."""
        wanted = set(self._chooser or ())
        venues = [e for e in self._entries() if e.ident in wanted]
        if len(venues) < 2:
            if self._loader.loaded:  # a list saved last time waits for the pins to be read
                self._chooser = None
            return False
        header = ft.Row([
            ft.Text(tn("map.shared_title", len(venues)), size=17, weight=ft.FontWeight.W_600, expand=True),
            ft.IconButton(ft.Icons.CLOSE, tooltip=t("common.close"), on_click=lambda _: self._close_chooser()),
        ])
        rows: list[ft.Control] = [
            ft.ListTile(
                leading=ft.Icon(ft.Icons.STOREFRONT if e.store else ft.Icons.EMOJI_EVENTS_OUTLINED),
                title=ft.Text(e.summary, size=13),
                dense=True,
                on_click=lambda _, tap=e.tap: tap(),
            )
            for e in _soonest_first(venues)
        ]
        self._show_panel([header, ft.Divider(height=1), *rows])
        return True

    def _close_chooser(self) -> None:
        self._chooser = None
        self._render_and_update()

    def _render_panel(self) -> None:
        if self._chooser and self._render_chooser():
            return
        store = next((p for p in self._store_places if p[0].event.store_id == self._selected_store), None)
        if store is not None:
            self._details.load_open(v.event.id for v in store)
            self._details.load_counts(store, self._s.board.now())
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
        badges: list[ft.Control] = [
            b
            for b in (price_badge(v.price), countdown_badge(v.days_until(today)), distance_badge(v.distance_km))
            if b is not None
        ]
        block: list[ft.Control] = [
            ft.Row([tk.tag(v.tournament.upper(), t("badge.tournament_type"))]),
            ft.Text(f"{r.date_text} · {label('region', r.region)}", size=14, weight=ft.FontWeight.W_600),
            ft.Text(r.organizer, size=13, color=tk.MUTED),
            ft.Text(r.venue, size=12, color=tk.MUTED, selectable=True),
        ]
        if badges:
            block.append(ft.Row(badges, spacing=6, wrap=True))
        players = self._players
        going = going_line(players, v.going)
        if going is not None:
            block.append(going)
        players_shown = self._panels.players_open(v.id)
        block += [
            ft.FilledButton(
                t("card.register"),
                icon=ft.Icons.OPEN_IN_NEW,
                tooltip=t("card.register_tip"),
                on_click=lambda _: self._register(v),
            ),
            ft.Row(
                [
                    going_button(players_shown, lambda: self._panels.show_players(v.id, not players_shown)),
                    prizes_button(self._panels.prizes_open(v.id), lambda: self._panels.toggle_prizes(v.id)),
                    ft.TextButton(
                        t("card.directions"),
                        icon=ft.Icons.DIRECTIONS,
                        on_click=lambda _: self._open(maps_link(r.venue)),
                    ),
                    event_page_button(r.page_url, self._open),
                ],
                spacing=0,
                wrap=True,
            ),
        ]
        if players_shown:
            block.append(
                players_strip(
                    v, players, self._panels, lambda value, what: tk.copy_to_clipboard(self._page, value, what)
                )
            )
        if self._panels.prizes_open(v.id):
            block.append(prize_table(v.prizes, v.prize_pictures, self._pictures))
        return block

    # ----------------------------------------------------------- actions

    def _register(self, v: RegionalView) -> None:
        self._open(v.regional.link)
        self._panels.show_players(v.id, True)

    def _redraw_panel(self) -> None:
        """What the panels' changes (a strip or the prize table opened or closed, a picture enlarged) redraw."""
        tk.save_settings(self._page, self._s.settings, self.save_into)
        self._render_panel()
        self._page.update()

    def _filters_changed(self) -> None:
        """Chips only change the pins; the camera stays where it is (rebuilding the map reloads every tile)."""
        self._focus_id = self._focus_store = None
        tk.save_settings(self._page, self._s.settings, self.save_into)
        self._render_and_update()

    def _select(self, regional_id: int | None) -> None:
        self._selected, self._selected_store, self._chooser = regional_id, None, None
        tk.save_settings(self._page, self._s.settings, self.save_into)
        self._render_and_update()

    def _select_store(self, store_id: int | None) -> None:
        self._selected_store, self._selected, self._chooser = store_id, None, None
        tk.save_settings(self._page, self._s.settings, self.save_into)
        self._render_and_update()

    def _toggle_favourite(self, store_id: int) -> None:
        if toggle_favourite_store(self._page, self._s, store_id):
            self.refresh()

    def _fit_all(self) -> None:
        """Move the camera to frame every pin; the window ignores a rebuilt map's initial camera, so it has to move."""
        self._focus_id = self._focus_store = None
        self._move_pending = False
        self._render()
        built = self._map
        if built is None:
            self._page.update()
            return
        target, zoom = self._framing()
        self._note_camera(target.latitude, target.longitude, zoom)
        self._markers.markers, self._home_layer.markers = self._layers()
        self._page.update()
        self._camera(lambda m: m.move_to(target, zoom), built)

    def _open(self, url: str) -> None:
        tk.open_url(self._page, self._s.browsers, url)

    def _render_and_update(self) -> None:
        self._render()
        self._page.update()


def _saved_camera(saved: MapFilters) -> tuple[float, float, float] | None:
    """Where the camera was left, when all of its saved values are there (``None`` until the map has been moved)."""
    if saved.center_latitude is None or saved.center_longitude is None or saved.zoom is None:
        return None
    return saved.center_latitude, saved.center_longitude, saved.zoom


def _located(coordinates: Coordinates | None) -> Coordinates:
    """A venue's position on the map. Only located venues get here: ``group_by_place`` and ``store_places`` leave the
    others out, so a missing position is a bug in the filtering, not something the map can show."""
    if coordinates is None:
        raise ValueError("a venue without coordinates reached the map")
    return coordinates


def _coordinates(v: RegionalView) -> fm.MapLatitudeLongitude:
    where = _located(v.coordinates)
    return fm.MapLatitudeLongitude(where.latitude, where.longitude)


def _store_coordinates(place: StorePlace) -> fm.MapLatitudeLongitude:
    where = _located(place[0].event.coordinates)
    return fm.MapLatitudeLongitude(where.latitude, where.longitude)


def _town(v: RegionalView) -> str:
    return v.city.split(",")[0]


def _day(v: RegionalView) -> str:
    """The first day, as pins show it."""
    return format_date(v.span.start, "day_month").upper() if v.span else t("map.tba")


def _summary(place: list[RegionalView]) -> str:
    """A tournament venue's tooltip line: city, type(s), first day, then the entry price or how many events."""
    first = place[0]
    kinds = listed_and(list(dict.fromkeys(PIN_TYPE_NAMES.get(v.tournament, v.tournament) for v in place)))
    parts = [_town(first), kinds, _day(first)]
    if len(place) > 1:
        parts.append(tn("count.events", len(place)))
    elif price := price_label(first.price):
        parts.append(price)
    return " · ".join(parts)


def _group_label(members: list[_Entry]) -> str:
    """A pin's label: the soonest venue's, then "+N" for every other event the pin stands for."""
    extra = sum(m.events for m in members) - 1
    return f"{members[0].label} +{extra}" if extra else members[0].label


def _ordinal(members: list[_Entry]) -> int:
    """The soonest day among a pin's venues as a number; undated venues count as the latest."""
    days = [m.day.toordinal() for m in members if m.day is not None]
    return min(days) if days else dt.date.max.toordinal()


def _soonest_first(members: list[_Entry]) -> list[_Entry]:
    return sorted(members, key=lambda m: _ordinal([m]))


def _same(a: list[fm.Marker], b: list[fm.Marker]) -> bool:
    """The same marker objects in the same order: nothing to send to the window."""
    return len(a) == len(b) and all(x is y for x, y in zip(a, b, strict=True))
