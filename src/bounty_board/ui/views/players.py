#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:03.889936
Revised: 2026/10/05 11:15:03.889936

Players tab: the people you register for tournaments. Every field is edited
in place (saved on Enter or when you leave it) and has a copy button; the
same details appear under a tournament when you press Register.
"""

import flet as ft

from bounty_board.application.players import InvalidPlayerField
from bounty_board.application.services import AppServices
from bounty_board.domain.players import PLAYER_FIELDS, Player
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.settings.fields import text_setting

HINTS = {"birth_date": "YYYY-MM-DD", "bandai_id": "digits only", "phone": "+34 600 000 000"}


class PlayersView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._confirm_delete: int | None = None
        self._list = ft.ListView(expand=True, spacing=10, padding=ft.Padding.only(right=12, bottom=20))
        add = ft.FilledTonalButton("Add player", icon=ft.Icons.PERSON_ADD_ALT_1, on_click=lambda _: self._add())
        note = ft.Text(
            "Saved on this PC only. Press Register on a tournament to copy these details into its form.",
            size=12,
            color=tk.MUTED,
        )
        self.control = ft.Column([ft.Row([add, note], spacing=12, wrap=True), self._list], expand=True, spacing=10)

    def refresh(self) -> None:
        players = self._s.players.all()
        self._list.controls = [self._card(p) for p in players] or [
            tk.empty_state("No players yet. Add yourself and anyone you register for.", ft.Icons.GROUP_OUTLINED)
        ]

    def _card(self, player: Player) -> ft.Container:
        title = ft.Text(player.display_name, size=16, weight=ft.FontWeight.W_600, expand=True)
        fields = [self._field(player, name, label, title) for name, label in PLAYER_FIELDS]
        return ft.Container(
            content=ft.Column(
                [ft.Row([title, *self._delete_controls(player)]), ft.Row(fields, wrap=True, spacing=12, run_spacing=8)],
                spacing=8,
            ),
            bgcolor=ft.Colors.SURFACE_CONTAINER_LOW,
            border=ft.Border.all(1, ft.Colors.OUTLINE_VARIANT),
            border_radius=12,
            padding=14,
        )

    def _field(self, player: Player, name: str, label: str, title: ft.Text) -> ft.Row:
        def save(text: str) -> str | None:
            try:
                saved = self._s.players.set_field(player.id, name, text)
            except InvalidPlayerField as ex:
                return str(ex)
            title.value = saved.display_name
            return None

        field = text_setting(label, getattr(player, name), save, hint=HINTS.get(name), width=240)

        def copy(_) -> None:
            value = (field.value or "").strip()
            if value:
                tk.copy_to_clipboard(self._page, value, label)
            else:
                tk.show_message(self._page, f"{label} is empty", error=True)

        return ft.Row(
            [field, ft.IconButton(ft.Icons.CONTENT_COPY, tooltip=f"Copy {label.lower()}", icon_size=18, on_click=copy)],
            spacing=0,
            tight=True,
        )

    def _delete_controls(self, player: Player) -> list[ft.Control]:
        if self._confirm_delete != player.id:
            return [ft.TextButton("Delete", icon=ft.Icons.DELETE_OUTLINE, on_click=lambda _: self._ask(player.id))]
        return [
            ft.Text(f"Delete {player.display_name}?", size=13),
            ft.FilledTonalButton("Delete", icon=ft.Icons.DELETE, on_click=lambda _: self._delete(player.id)),
            ft.TextButton("Keep", on_click=lambda _: self._ask(None)),
        ]

    def _add(self) -> None:
        self._s.players.add()
        self._rerender()

    def _ask(self, player_id: int | None) -> None:
        self._confirm_delete = player_id
        self._rerender()

    def _delete(self, player_id: int) -> None:
        self._s.players.delete(player_id)
        self._confirm_delete = None
        self._rerender()

    def _rerender(self) -> None:
        self.refresh()
        self._page.update()
