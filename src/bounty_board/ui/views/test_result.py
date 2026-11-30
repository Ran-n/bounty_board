#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 23:10:35.148413
Revised: 2026/11/15 00:18:04.745957

Saying how a test notification went, the same way for yours (Alerts tab) and
a player's (their card): sent on which channels, which ones failed and why,
or that there was nowhere to send it.
"""

from collections.abc import Mapping

import flet as ft

from bounty_board.application.dispatch import DispatchResult
from bounty_board.i18n import t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import channel_label, listed


def show_test_result(page: ft.Page, result: DispatchResult, nowhere: str, names: Mapping[int, str]) -> None:
    """Show the outcome of a test send; ``nowhere`` is the message for when no channel took it, ``names`` says who
    the players in the deliveries are."""
    if not result.deliveries:
        tk.show_message(page, nowhere, error=True)
    elif result.failures:
        failed = t("common.sentence_separator").join(
            f"{channel_label(d.channel, names)}: {d.error}" for d in result.failures
        )
        tk.show_message(page, t("alerts.some_failed", failures=failed), error=True)
    else:
        tk.show_message(
            page, t("alerts.test_sent", channels=listed(channel_label(d.channel, names) for d in result.deliveries))
        )
