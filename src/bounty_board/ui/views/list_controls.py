#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 17:24:26.915031
Revised: 2026/11/15 00:17:56.913030

The order button and the search box that the list tabs share: a list has two orders (the button shows the one in
force and a click switches to the other), and a search box that is saved when it is left or submitted.
"""

from collections.abc import Callable

import flet as ft

from bounty_board.i18n import t


class OrderButton:
    """The button that switches a list between its two orders: it shows the order in force, and its tooltip says
    which order a click goes to. ``key_prefix`` names the catalog section holding the order names (``events``)."""

    def __init__(
        self,
        key_prefix: str,
        orders: tuple[str, ...],
        icons: dict[str, ft.IconData],
        saved: str,
        changed: Callable[[], None],
    ) -> None:
        self._prefix = key_prefix
        self._orders = orders
        self._icons = icons
        self._changed = changed
        self.order = saved if saved in orders else orders[0]
        """The order in force."""
        self.control = ft.OutlinedButton(on_click=lambda _: self.switch())
        self._show()

    def switch(self) -> None:
        """The order button: there are two orders, so a click goes to the other one."""
        self.order = self._other(self.order)
        self._show()
        self._changed()

    def _other(self, order: str) -> str:
        return self._orders[1 - self._orders.index(order)]

    def _show(self) -> None:
        other = self._other(self.order)
        self.control.content = t(f"{self._prefix}.order_{self.order}")
        self.control.icon = self._icons[self.order]
        self.control.tooltip = t(f"{self._prefix}.order_switch", order=t(f"{self._prefix}.order_{other}"))


def search_field(hint: str, value: str, on_change: Callable[[object], None], save: Callable[[], None]) -> ft.TextField:
    """A search box: ``on_change`` as it is typed; ``save`` when it is left or submitted (Enter)."""
    return ft.TextField(
        value=value,
        hint_text=hint,
        prefix_icon=ft.Icons.SEARCH,
        dense=True,
        expand=True,
        on_change=on_change,
        on_blur=lambda _: save(),
        on_submit=lambda _: save(),
    )
