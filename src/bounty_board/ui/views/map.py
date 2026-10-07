#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.137488
Revised: 2026/10/07 10:04:00.281512

Map tab: upcoming tournaments (Regionals, Treasure Cups, Extra Grand Battles)
on a quiet basemap that follows the theme (Esri light or dark gray canvas, no
API key needed), plus home.

Zoomed out, each venue is a dot; from ``LABEL_ZOOM`` in it becomes a pill with
the city and tournament type over the date and entry price. Events at the same
venue share one pin. Tapping a pin opens a side panel with those events.
Type and region chips (remembered between runs) pick what is shown; the
Tournaments list's "Map" button focuses one event here, whatever the chips
say. Tile credits sit behind the ⓘ button in the corner, as the tile
licences require. The home button under the zoom buttons picks the home
location by clicking the map: the base for distances and store events. The
"Store events" chip adds a pin per store near home (map_stores); the Stores
tab's "Map" button focuses one here, whatever the chip says.

Chips only swap pins and the camera stays put; focusing moves the existing
camera. The map is only rebuilt for "Show every pin" or a theme change, since
a rebuild reloads every tile.
"""

import datetime as dt
from collections.abc import Awaitable, Callable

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
from bounty_board.ui.formatting import countdown, distance_label, maps_link, price_label
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.chip_filter import ChipFilter
from bounty_board.ui.views.event_bits import picture_viewer, player_strip, price_badge, prize_table
from bounty_board.ui.views.map_stores import StorePlace, store_panel, store_pin, store_places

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
LABEL_ZOOM = 5.0
"""From this zoom in, pins show date and price; below it they are dots."""
PIN_WIDTH, PIN_HEIGHT = 200, 60
PIN_TYPE_NAMES = {"Extra Grand Battle": "EGB"}
"""Shorter tournament type names where pin space is tight."""
DOT_SIZE = 18
PANEL_WIDTH = 360
_SHADOW = ft.BoxShadow(blur_radius=6, color=ft.Colors.with_opacity(0.35, ft.Colors.BLACK), offset=ft.Offset(0, 2))


class MapView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        saved = services.settings.current.view.map
        self._types = ChipFilter(saved.types, self._filters_changed)
        self._regions = ChipFilter(saved.regions, self._filters_changed, lambda r: label("region", r))
        self._places: list[list[RegionalView]] = []
        self._focus_id: int | None = None
        self._selected: int | None = None
        """ID of the first Regional at the pin whose panel is open."""
        self._stores_chip = ft.Chip(
            label=t("map.store_events"),
            leading=ft.Icon(ft.Icons.STOREFRONT_OUTLINED),
            selected=saved.stores,
            on_select=lambda _: self._filters_changed(),
        )
        self._store_places: list[StorePlace] = []
        self._focus_store: int | None = None
        self._selected_store: int | None = None
        """TCG+ ID of the store whose panel is open."""
        self._move_pending = False
        """Move the camera to the focused event on the next refresh (when the map already exists)."""
        self._pin_cache = CardCache()
        self._prizes_open: set[int] = set()
        self._players_open: set[int] = set()
        self._map: fm.Map | None = None
        self._markers = fm.MarkerLayer(markers=[])
        self._home_layer = fm.MarkerLayer(markers=[])
        self._picking_home = False
        """The next click on the map sets the home location."""
        self._pick_button = ft.IconButton(
            ft.Icons.ADD_HOME_OUTLINED,
            selected_icon=ft.Icons.CLOSE,
            tooltip=t("map.pick_home"),
            on_click=lambda _: self._toggle_picking(),
        )
        self._map_dark: bool | None = None
        self._rebuild = True
        self._zoom = LABEL_ZOOM
        self._status = ft.Text(size=12, color=tk.MUTED)
        self._holder = ft.Container(expand=True, border_radius=12, clip_behavior=ft.ClipBehavior.ANTI_ALIAS)
        self._panel = ft.Container(visible=False, width=PANEL_WIDTH)
        self._holder.left = self._holder.top = self._holder.right = self._holder.bottom = 0
        stage = ft.Stack([self._holder, ft.Container(self._camera_buttons(), right=12, top=12)], expand=True)
        self.control = ft.Column(
            [
                ft.Row([self._stores_chip], spacing=6),
                self._types.control,
                self._regions.control,
                self._status,
                ft.Row([stage, self._panel], expand=True, spacing=12),
            ],
            expand=True,
            spacing=8,
        )

    # ------------------------------------------------------------ public

    def refresh(self) -> None:
        board = self._s.board
        views = board.regionals()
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
        if self._rebuild or self._map is None or self._map_dark != themes.active().dark:
            self._holder.content = self._build_map()
            self._rebuild = self._move_pending = False
        elif self._move_pending:
            self._move_pending = False
            self._move_to_focus()
        self._markers.markers = self._pins()
        self._home_layer.markers = self._home_pin()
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

    # --------------------------------------------------------------- map

    def _build_map(self) -> fm.Map:
        palette = themes.active()
        self._map_dark = palette.dark
        home = self._s.settings.current.home
        points = [_coordinates(p[0]) for p in self._places] + [_store_coordinates(p) for p in self._store_places]
        if home.is_set:
            points.append(fm.MapLatitudeLongitude(home.latitude, home.longitude))
        focus = self._focus_point()
        fit = None
        if focus is not None:
            center, zoom = focus, FOCUS_ZOOM
        else:
            center, zoom = (points[0] if points else EUROPE), 4.5
            if len(points) >= 2:
                # Frame every pin (home included); otherwise centre on what there is.
                fit = fm.CameraFit(coordinates=points, padding=ft.Padding.all(64), max_zoom=9)
        self._zoom = zoom if fit is None else 0.0  # a camera fit reports its real zoom on the first move event
        base, labels = TILES[palette.dark]
        self._map = fm.Map(
            expand=True,
            bgcolor=palette.surface,
            initial_center=center,
            initial_zoom=zoom,
            initial_camera_fit=fit,
            min_zoom=2,
            max_zoom=TILE_MAX_ZOOM + 2,
            on_position_change=self._on_move,
            on_tap=self._on_tap,
            layers=[
                fm.TileLayer(url_template=base, user_agent_package_name=USER_AGENT, max_native_zoom=TILE_MAX_ZOOM),
                fm.TileLayer(url_template=labels, user_agent_package_name=USER_AGENT, max_native_zoom=TILE_MAX_ZOOM),
                self._home_layer,
                self._markers,
                self._attribution(palette),
            ],
        )
        return self._map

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

    def _camera_buttons(self) -> ft.Container:
        def run(action: Callable[[fm.Map], Awaitable[None]]) -> None:
            async def move() -> None:
                if self._map is not None:
                    await action(self._map)

            self._page.run_task(move)

        return ft.Container(
            content=ft.Column(
                [
                    ft.IconButton(
                        ft.Icons.ADD, tooltip=t("map.zoom_in"), on_click=lambda _: run(lambda m: m.zoom_in())
                    ),
                    ft.IconButton(
                        ft.Icons.REMOVE, tooltip=t("map.zoom_out"), on_click=lambda _: run(lambda m: m.zoom_out())
                    ),
                    ft.IconButton(ft.Icons.FIT_SCREEN, tooltip=t("map.show_all"), on_click=lambda _: self._fit_all()),
                    self._pick_button,
                ],
                spacing=0,
                tight=True,
            ),
            bgcolor=ft.Colors.SURFACE_CONTAINER_LOW,
            border_radius=10,
            border=ft.Border.all(1, ft.Colors.OUTLINE_VARIANT),
            shadow=ft.BoxShadow(blur_radius=8, color=ft.Colors.with_opacity(0.3, ft.Colors.BLACK)),
        )

    def _home_pin(self) -> list[fm.Marker]:
        home = self._s.settings.current.home
        if not home.is_set:
            return []
        palette = themes.active()
        return [
            fm.Marker(
                content=ft.Container(
                    content=ft.Icon(ft.Icons.HOME_ROUNDED, color=palette.on_role, size=16),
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
        ]

    def _pins(self) -> list[fm.Marker]:
        """Every pin; pins that look the same are reused, so a refresh sends the window only what changed."""
        theme, labelled = themes.active(), self._zoom >= LABEL_ZOOM
        pins = [
            self._pin_cache.get(
                ("event", tuple(place), self._is_selected(place), labelled, self._role(place[0]), theme),
                lambda place=place: self._pin(place),
            )
            for place in self._places
        ]
        pins += [
            self._pin_cache.get(
                ("store", place, place[0].event.store_id == self._selected_store, labelled, theme),
                lambda place=place: store_pin(
                    place, place[0].event.store_id == self._selected_store, labelled, self._select_store
                ),
            )
            for place in self._store_places
        ]
        self._pin_cache.done()
        return pins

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

        async def move() -> None:
            await built.move_to(target, FOCUS_ZOOM)

        self._page.run_task(move)

    def _pin(self, place: list[RegionalView]) -> fm.Marker:
        palette = themes.active()
        first = place[0]
        fill = palette.fg if self._is_selected(place) else palette.role(self._role(first))
        tooltip = "\n".join(f"{v.tournament} · {v.city} · {v.regional.date_text}" for v in place)
        if self._zoom < LABEL_ZOOM:
            content, width, height, alignment = self._dot(place, fill), DOT_SIZE, DOT_SIZE, ft.Alignment.CENTER
        else:
            content, width, height, alignment = self._label(place, fill), PIN_WIDTH, PIN_HEIGHT, ft.Alignment.TOP_CENTER
        content.tooltip = tooltip
        return fm.Marker(
            content=ft.GestureDetector(
                content=content, on_tap=lambda _: self._select(first.id), mouse_cursor=ft.MouseCursor.CLICK
            ),
            coordinates=_coordinates(first),
            width=width,
            height=height,
            alignment=alignment,
        )

    def _label(self, place: list[RegionalView], fill: str) -> ft.Column:
        """Zoomed in: a pill with city and type over date and price (or the event count), pointing at the venue."""
        palette, first = themes.active(), place[0]
        town = first.city.split(",")[0]
        day = format_date(first.span.start, "day_month").upper() if first.span else t("map.tba")
        kinds = " + ".join(dict.fromkeys(PIN_TYPE_NAMES.get(v.tournament, v.tournament) for v in place))
        if len(place) > 1:
            top, bottom = f"{town} · {kinds}", t("map.from_day", day=day, events=tn("count.events", len(place)))
        else:
            price = price_label(first.price)
            top, bottom = f"{town} · {kinds}", f"{day} · {price}" if price else day
        pill = ft.Container(
            content=ft.Column(
                [
                    ft.Text(top, size=11, weight=ft.FontWeight.BOLD, color=palette.bg, no_wrap=True),
                    ft.Text(bottom, size=10, color=palette.bg, no_wrap=True),
                ],
                spacing=0,
                tight=True,
                horizontal_alignment=ft.CrossAxisAlignment.CENTER,
            ),
            bgcolor=fill,
            border=ft.Border.all(1.5, palette.bg),
            border_radius=10,
            padding=ft.Padding.symmetric(horizontal=8, vertical=3),
            shadow=_SHADOW,
        )
        return ft.Column(
            [pill, ft.Icon(ft.Icons.ARROW_DROP_DOWN, color=fill, size=22, offset=ft.Offset(0, -0.45))],
            spacing=0,
            tight=True,
            horizontal_alignment=ft.CrossAxisAlignment.CENTER,
        )

    def _dot(self, place: list[RegionalView], fill: str) -> ft.Container:
        """Zoomed out: a small dot (with the event count when several share the venue), so pins don't pile up."""
        palette = themes.active()
        count = ft.Text(str(len(place)), size=10, weight=ft.FontWeight.BOLD, color=palette.bg)
        return ft.Container(
            content=count if len(place) > 1 else None,
            bgcolor=fill,
            border=ft.Border.all(2, palette.bg),
            border_radius=DOT_SIZE / 2,
            alignment=ft.Alignment.CENTER,
            shadow=_SHADOW,
        )

    def _role(self, v: RegionalView) -> str:
        today, remind = self._s.board.today(), self._s.settings.current.remind_days_before
        days = v.days_until(today)
        if v.is_past(today):
            return "removed"
        return "soon" if days is not None and days <= remind else "accent"

    def _is_selected(self, place: list[RegionalView]) -> bool:
        return self._selected is not None and any(v.id == self._selected for v in place)

    def _on_move(self, e: fm.MapPositionChangeEvent) -> None:
        """Swap dots and labels when the zoom crosses ``LABEL_ZOOM``; otherwise just remember it."""
        zoom = e.camera.zoom
        crossed = (zoom >= LABEL_ZOOM) != (self._zoom >= LABEL_ZOOM)
        self._zoom = zoom
        if crossed:
            self._markers.markers = self._pins()
            self._page.update()

    # -------------------------------------------------------------- home

    def _toggle_picking(self) -> None:
        self._picking_home = not self._picking_home
        self._pick_button.selected = self._picking_home
        self._pick_button.tooltip = t("common.cancel") if self._picking_home else t("map.pick_home")
        self._refresh_and_update()

    def _on_tap(self, e: fm.MapTapEvent) -> None:
        if not self._picking_home:
            return
        point = Coordinates(e.coordinates.latitude, e.coordinates.longitude)
        self._s.geocoding.set_home_at(point)
        self._toggle_picking()
        self._s.scheduler.trigger_check()  # search store events around the new home now
        tk.show_message(self._page, t("map.home_set"))

    # ------------------------------------------------------------- panel

    def _render_panel(self) -> None:
        store = next((p for p in self._store_places if p[0].event.store_id == self._selected_store), None)
        if store is not None:
            body = store_panel(
                store, self._s.board.today(), self._open, self._toggle_favourite, lambda: self._select_store(None)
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
            ft.Row([tk.badge(v.tournament.upper(), "accent", t("badge.tournament_type"))]),
            ft.Text(f"{r.date_text} · {label('region', r.region)}", size=14, weight=ft.FontWeight.W_600),
            ft.Text(r.organizer, size=13, color=tk.MUTED),
            ft.Text(r.venue, size=12, color=tk.MUTED, selectable=True),
        ]
        if badges:
            block.append(ft.Row(badges, spacing=6, wrap=True))
        block += [
            ft.FilledButton(
                t("card.register"),
                icon=ft.Icons.OPEN_IN_NEW,
                tooltip=t("card.register_tip"),
                on_click=lambda _: self._register(v),
            ),
            ft.Row(
                [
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
        if v.id in self._players_open:
            block.append(
                player_strip(
                    self._s.players.all(),
                    lambda value, what: tk.copy_to_clipboard(self._page, value, what),
                    lambda: self._show_players(v.id, False),
                )
            )
        if prizes_open:
            block.append(
                prize_table(
                    v.prizes,
                    v.prize_pictures,
                    picture_viewer(self._page, self._s.pictures.image),
                    self._s.pictures.image,
                )
            )
        return block

    # ----------------------------------------------------------- actions

    def _register(self, v: RegionalView) -> None:
        self._open(v.regional.link)
        self._show_players(v.id, True)

    def _show_players(self, regional_id: int, show: bool) -> None:
        if show:
            self._players_open.add(regional_id)
        else:
            self._players_open.discard(regional_id)
        self._render_panel()
        self._page.update()

    def _filters_changed(self) -> None:
        """Chips only change the pins; the camera stays where it is (rebuilding the map reloads every tile)."""
        self._focus_id = self._focus_store = None
        self._s.settings.update(self.save_into)
        self._refresh_and_update()

    def _select(self, regional_id: int | None) -> None:
        self._selected, self._selected_store = regional_id, None
        self._refresh_and_update()

    def _select_store(self, store_id: int | None) -> None:
        self._selected_store, self._selected = store_id, None
        self._refresh_and_update()

    def _toggle_favourite(self, store_id: int) -> None:
        self._s.stores.toggle_favourite(store_id)
        self._refresh_and_update()

    def _toggle_prizes(self, regional_id: int) -> None:
        self._prizes_open ^= {regional_id}
        self._render_panel()
        self._page.update()

    def _fit_all(self) -> None:
        self._focus_id = self._focus_store = None
        self._rebuild = True
        self._refresh_and_update()

    def _open(self, url: str) -> None:
        tk.open_url(self._page, url)

    def _refresh_and_update(self) -> None:
        self.refresh()
        self._page.update()


def _coordinates(v: RegionalView) -> fm.MapLatitudeLongitude:
    return fm.MapLatitudeLongitude(v.coordinates.latitude, v.coordinates.longitude)


def _store_coordinates(place: StorePlace) -> fm.MapLatitudeLongitude:
    where = place[0].event.coordinates
    return fm.MapLatitudeLongitude(where.latitude, where.longitude)
