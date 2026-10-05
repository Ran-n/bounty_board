#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.137488
Revised: 2026/10/05 09:28:46.000979

Map tab: upcoming Regionals in followed regions on OpenStreetMap, plus home.
Tapping a marker shows that event in a panel below the map.
"""

import flet as ft
import flet_map as fm

from bounty_board.application.board import RegionalView
from bounty_board.application.board_filters import RegionalFilter, filter_regionals
from bounty_board.application.services import AppServices
from bounty_board.domain.preferences import ALL_REGIONS
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import countdown, distance_label

TILES = "https://tile.openstreetmap.org/{z}/{x}/{y}.png"
USER_AGENT = "bounty_board"
EUROPE = fm.MapLatitudeLongitude(48.5, 9.0)


class MapView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._shown: list[RegionalView] = []
        self._status = ft.Text(size=12, color=tk.MUTED)
        self._panel = ft.Container(visible=False)
        self._holder = ft.Container(expand=True, border_radius=12, clip_behavior=ft.ClipBehavior.ANTI_ALIAS)
        self.control = ft.Column([self._status, self._holder, self._panel], expand=True, spacing=8)

    def refresh(self) -> None:
        settings, board = self._s.settings.current, self._s.board
        views = board.regionals()
        regions = frozenset() if ALL_REGIONS in settings.regions else frozenset(settings.regions)
        upcoming = filter_regionals(views, RegionalFilter(regions=regions), board.today())
        self._shown = [v for v in upcoming if v.coordinates is not None]
        missing = len(upcoming) - len(self._shown)
        self._status.value = f"{len(self._shown)} upcoming Regionals in your regions on the map" + (
            f" · {missing} not located yet (looked up in the background)" if missing else ""
        )
        self._holder.content = self._map()
        self._panel.visible = False

    def _map(self) -> fm.Map:
        home = self._s.settings.current.home
        markers = [self._marker(v) for v in self._shown]
        if home.is_set:
            markers.append(
                fm.Marker(
                    content=ft.Icon(ft.Icons.HOME, color=tk.color("info"), size=28, tooltip=f"Home: {home.label}"),
                    coordinates=fm.MapLatitudeLongitude(home.latitude, home.longitude),
                )
            )
        center = fm.MapLatitudeLongitude(home.latitude, home.longitude) if home.is_set else EUROPE
        points = [m.coordinates for m in markers]
        # Frame every pin (home included) when there are at least two; otherwise centre on what there is.
        fit = fm.CameraFit(coordinates=points, padding=ft.Padding.all(48), max_zoom=9) if len(points) >= 2 else None
        return fm.Map(
            expand=True,
            bgcolor=themes.active().surface,
            initial_center=points[0] if len(points) == 1 else center,
            initial_zoom=4.5,
            initial_camera_fit=fit,
            min_zoom=2,
            max_zoom=17,
            layers=[
                fm.TileLayer(url_template=TILES, user_agent_package_name=USER_AGENT),
                fm.MarkerLayer(markers=markers),
                fm.SimpleAttribution(text="OpenStreetMap contributors"),
            ],
        )

    def _marker(self, v: RegionalView) -> fm.Marker:
        return fm.Marker(
            content=ft.GestureDetector(
                content=ft.Icon(
                    ft.Icons.LOCATION_ON,
                    color=tk.color("accent"),
                    size=32,
                    tooltip=f"{v.city} · {v.regional.date_text}",
                ),
                on_tap=lambda _: self._select(v),
                mouse_cursor=ft.MouseCursor.CLICK,
            ),
            coordinates=fm.MapLatitudeLongitude(v.coordinates.latitude, v.coordinates.longitude),
            width=34,
            height=34,
        )

    def _select(self, v: RegionalView) -> None:
        r = v.regional
        details = [f"{r.date_text} · {r.organizer} · {r.region}", r.venue]
        extra = [x for x in (countdown(v.days_until(self._s.board.today())), distance_label(v.distance_km)) if x]
        self._panel.content = ft.Row(
            [
                ft.Column(
                    [ft.Text(v.city, size=16, weight=ft.FontWeight.W_600)]
                    + [ft.Text(line, size=13, color=tk.MUTED) for line in details]
                    + ([ft.Row([tk.badge(x) for x in extra], spacing=6)] if extra else []),
                    spacing=2,
                    expand=True,
                ),
                ft.FilledTonalButton(
                    "Register", icon=ft.Icons.OPEN_IN_NEW, on_click=lambda _: tk.open_url(self._page, r.link)
                ),
                ft.IconButton(ft.Icons.CLOSE, tooltip="Close", on_click=lambda _: self._close_panel()),
            ],
            vertical_alignment=ft.CrossAxisAlignment.START,
        )
        self._panel.bgcolor = ft.Colors.SURFACE_CONTAINER_LOW
        self._panel.border_radius = 12
        self._panel.padding = 14
        self._panel.visible = True
        self._page.update()

    def _close_panel(self) -> None:
        self._panel.visible = False
        self._page.update()
