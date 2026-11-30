#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 18:05:27.795442
Revised: 2026/11/15 21:50:48.223974

The order button and the search box the list tabs share: a click switches to the other order and says which one
it goes to; the search box saves when it is left or submitted."""

from unittest.mock import MagicMock

import flet as ft

from bounty_board.domain.view_state import EVENT_ORDERS
from bounty_board.i18n import t
from bounty_board.ui.views.events import ORDER_ICONS
from bounty_board.ui.views.list_controls import OrderButton, search_field


def test_the_button_shows_the_order_in_force_and_a_click_goes_to_the_other():
    changed = MagicMock()
    button = OrderButton("events", EVENT_ORDERS, ORDER_ICONS, "published", changed)
    assert button.order == "published"
    assert button.control.content == t("events.order_published")
    assert button.control.tooltip == t("events.order_switch", order=t("events.order_soon"))
    button.control.on_click(None)
    assert button.order == "soon" and button.control.content == t("events.order_soon")
    assert button.control.icon == ORDER_ICONS["soon"]
    changed.assert_called_once_with()


def test_an_order_not_offered_falls_back_to_the_first():
    button = OrderButton("events", EVENT_ORDERS, ORDER_ICONS, "nonsense", MagicMock())
    assert button.order == EVENT_ORDERS[0]


def test_the_search_box_saves_when_left_or_submitted_and_reports_each_change():
    changed, save = MagicMock(), MagicMock()
    field = search_field("Search", "trip", changed, save)
    assert field.value == "trip" and field.hint_text == "Search" and isinstance(field, ft.TextField)
    field.on_change("x")
    changed.assert_called_once_with("x")
    field.on_blur(None)
    field.on_submit(None)
    assert save.call_count == 2
