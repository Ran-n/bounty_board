#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.538978
Revised: 2026/10/27 16:16:20.909225

Entering store events from the app, shared by the Stores tab and the Map
tab's store panel: a "Register on TCG+:" label, then one chip per player
signed in to TCG+ (Players tab). A player not yet in reads as a button in the
accent colour ("+ name"); a registered one turns green ("✓ name registered"),
so you can see at a glance who is in. Clicking a chip registers the player;
clicking a registered one asks in place before withdrawing their entry.

Register only goes through when TCG+ allows it for the event; otherwise the
message says why, and opens the TCG+ page when the rest has to happen
there. A withdrawal TCG+ won't take from the app opens the event's TCG+
page in the app's TCG+ window, signed in as that player, to cancel there;
once that window closes, TCG+ is asked whether the entry is gone. With
nobody signed in, a Register button says where to sign in.
"""

import datetime as dt
import logging
import threading
from collections.abc import Callable

import flet as ft

from bounty_board.application.board import StoreEventView
from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store_entries import Area, SignedOutError, SignInWindowError
from bounty_board.application.services import AppServices
from bounty_board.domain.players import Player
from bounty_board.domain.store_entries import EntryOutcome, EntryResult
from bounty_board.i18n import format_date, t
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk

logger = logging.getLogger("bounty_board.ui.views.store_entry")

FINISH_ON_SITE = {EntryOutcome.NEEDS_SITE, EntryOutcome.NEEDS_ADDRESS}
"""Outcomes after which the event's TCG+ page is opened to finish there."""
WINDOW_THREAD = "bounty-board-cancel-window"
GOOD = {
    EntryOutcome.REGISTERED,
    EntryOutcome.WAITLISTED,
    EntryOutcome.ALREADY_ENTERED,
    EntryOutcome.CANCELLED,
    EntryOutcome.CANCEL_ON_SITE,
}
"""Outcomes reported as news, not as a problem."""

type Slot = tuple[int, int]
"""(event ID, player ID)."""


class EntryActions:
    def __init__(self, page: ft.Page, services: AppServices, rerender: Callable[[], None]) -> None:
        self._page = page
        self._s = services
        self._rerender = rerender
        self._players: list[Player] = []
        """Saved players signed in to TCG+, in the Players tab's order."""
        self._confirming: set[Slot] = set()
        """Entries whose chip was clicked once: the next click withdraws."""
        self._busy: set[Slot] = set()

    def refresh(self) -> None:
        """Re-read who is signed in; call before building cards."""
        try:
            accounts = self._s.entries.accounts()
        except SecretVaultError as ex:
            logger.error("TCG+ sessions unreadable: %s", ex)
            accounts = {}
        self._players = [p for p in self._s.players.all() if p.id in accounts]

    @property
    def players(self) -> list[Player]:
        """Players signed in to TCG+, in the Players tab's order."""
        return list(self._players)

    def entered_by(self, event_id: int, player_ids: frozenset[int]) -> bool:
        """Whether any of these players is entered in the event on TCG+; not read yet counts as not entered."""
        return any(self._s.entries.entered(player_id, event_id) is True for player_id in player_ids)

    def key(self, v: StoreEventView) -> tuple:
        """Everything the entry row of a card shows, for the card cache."""
        i = v.event.id
        return tuple(
            (p.id, p.handle, self._s.entries.entered(p.id, i), (i, p.id) in self._confirming, (i, p.id) in self._busy)
            for p in self._players
        )

    def row(self, v: StoreEventView, now: dt.datetime) -> list[ft.Control]:
        """The entry row of an event card; nothing for events that can't be entered any more."""
        e = v.event
        if v.removed_at is not None or e.cancelled or v.is_past(now):
            return []
        if not self._players:
            return [
                ft.Row([
                    ft.FilledButton(
                        t("entry.register"),
                        icon=ft.Icons.HOW_TO_REG,
                        tooltip=t("entry.register_tip"),
                        on_click=lambda _: tk.show_message(self._page, t("entry.sign_in_first"), error=True),
                    )
                ])
            ]
        confirming = next((p for p in self._players if (e.id, p.id) in self._confirming), None)
        if confirming is not None:
            return [self._confirm(v, confirming)]
        chips: list[ft.Control] = [
            ft.Text(t("entry.row_label"), size=12, color=tk.MUTED, tooltip=t("entry.row_tip")),
            *(self._chip(v, p) for p in self._players),
        ]
        return [ft.Row(chips, spacing=6, wrap=True, vertical_alignment=ft.CrossAxisAlignment.CENTER)]

    def _chip(self, v: StoreEventView, player: Player) -> ft.Chip:
        slot = (v.event.id, player.id)
        entered = bool(self._s.entries.entered(player.id, v.event.id))  # not read yet looks like not entered
        busy = slot in self._busy
        leading, text, colour, bgcolor, border = _chip_style(player, entered, busy)
        return ft.Chip(
            label=ft.Text(text, size=13, weight=ft.FontWeight.W_600, color=colour),
            leading=leading,
            bgcolor=bgcolor,
            selected_color=bgcolor,
            border_side=border,
            selected=entered,
            show_checkmark=False,
            disabled=busy,
            tooltip=t("entry.cancel_tip" if entered else "entry.register_player", name=player.handle),
            on_select=lambda _: self._ask(slot) if entered else self._run(v, player, self._s.entries.register),
        )

    def _confirm(self, v: StoreEventView, player: Player) -> ft.Row:
        slot = (v.event.id, player.id)
        busy = slot in self._busy
        palette = themes.active()
        danger = palette.role("danger")
        return ft.Row(
            [
                ft.Text(t("entry.confirm_cancel", name=player.handle), size=13),
                ft.FilledButton(
                    t("entry.cancel"),
                    icon=ft.Icons.EVENT_BUSY,
                    disabled=busy,
                    bgcolor=danger,
                    color=palette.on(danger),
                    on_click=lambda _: self._withdraw(v, player),
                ),
                ft.TextButton(t("entry.keep"), disabled=busy, on_click=lambda _: self._keep(slot)),
            ],
            spacing=6,
            wrap=True,
            vertical_alignment=ft.CrossAxisAlignment.CENTER,
        )

    # ------------------------------------------------------------- actions

    def _ask(self, slot: Slot) -> None:
        self._confirming = {s for s in self._confirming if s[0] != slot[0]} | {slot}
        self._rerender()

    def _keep(self, slot: Slot) -> None:
        self._confirming.discard(slot)
        self._rerender()

    def _withdraw(self, v: StoreEventView, player: Player) -> None:
        result = self._run(v, player, self._s.entries.cancel)
        self._confirming.discard((v.event.id, player.id))
        if result is not None and result.outcome is EntryOutcome.CANCEL_ON_SITE:
            self._open_window(v, player)
        self._rerender()

    def _run(self, v: StoreEventView, player: Player, action: Callable[[int, int], EntryResult]) -> EntryResult | None:
        """Run ``action`` for the player and report its outcome; ``None`` when it failed (also reported)."""
        e = v.event
        slot = (e.id, player.id)
        self._busy.add(slot)
        self._rerender()
        try:
            result = action(player.id, e.id)
        except SignedOutError:
            tk.show_message(self._page, t("entry.signed_out", name=player.handle), error=True)
            self.refresh()
            return None
        except (SourceError, SecretVaultError) as ex:
            tk.show_message(self._page, t("entry.failed", error=ex), error=True)
            return None
        else:
            self._report(v, player, result)
            return result
        finally:
            self._busy.discard(slot)
            self._rerender()

    def _open_window(self, v: StoreEventView, player: Player) -> None:
        """Cancel on the event's TCG+ page, in the TCG+ window; the chip waits until that window closes."""
        self._busy.add((v.event.id, player.id))
        over = tk.app_area(self._page)
        threading.Thread(target=self._cancel_on_site, args=(v, player, over), name=WINDOW_THREAD, daemon=True).start()

    def _cancel_on_site(self, v: StoreEventView, player: Player, over: Area | None) -> None:
        """Worker thread: waits for the TCG+ window to close, then hands the outcome to the page's event loop."""
        e = v.event
        result, problem, signed_out, in_browser = None, "", False, False
        try:
            result = self._s.entries.cancel_on_site(player.id, e.id, e.link, over)
        except SignInWindowError as ex:
            problem, in_browser = t("entry.window_failed", error=ex), True
        except SignedOutError:
            problem, signed_out = t("entry.signed_out", name=player.handle), True
        except (SourceError, SecretVaultError) as ex:
            problem = t("entry.failed", error=ex)
        except Exception as ex:  # a bug: logged in full, and the chip works again instead of spinning
            logger.exception("cancelling player %d's TCG+ entry %d on the site failed", player.id, e.id)
            problem = t("entry.failed", error=f"{type(ex).__name__}: {ex}")

        async def show() -> None:
            self._busy.discard((e.id, player.id))
            if result is not None:
                self._report(v, player, result)
            else:
                tk.show_message(self._page, problem, error=True)
                if in_browser:
                    tk.open_url(self._page, self._s.browsers, e.link)
                if signed_out:
                    self.refresh()
            self._rerender()

        try:
            self._page.run_task(show)
        except RuntimeError as ex:  # the window closed meanwhile
            logger.info("TCG+ cancel of player %d not shown: window already closed (%s)", player.id, ex)

    def _report(self, v: StoreEventView, player: Player, result: EntryResult) -> None:
        e = v.event
        text = t(
            f"entry.outcome.{result.outcome}",
            name=player.handle,
            store=e.store_name,
            when=format_date(e.starts_at, "weekday_day_month_time"),
            detail=result.detail,
        )
        tk.show_message(self._page, text, error=result.outcome not in GOOD)
        if result.outcome in FINISH_ON_SITE:
            tk.open_url(self._page, self._s.browsers, e.link)


def _chip_style(
    player: Player, entered: bool, busy: bool
) -> tuple[ft.Control, str, str | None, str | None, ft.BorderSide]:
    """How a player's chip looks: leading control, label, label colour, background and border.

    Not entered reads as a button in the accent colour; entered is the theme's green status role (the NEW
    badge's), readable in every theme. A running request keeps the look, with a progress ring and "name…".
    """
    if entered:
        palette = themes.active()
        ink = palette.ink("new")
        leading: ft.Control = ft.Icon(ft.Icons.CHECK_CIRCLE, size=16, color=ink)
        text, colour, bgcolor = t("entry.registered_chip", name=player.handle), ink, palette.tint("new")
        border = ft.BorderSide(0, ft.Colors.TRANSPARENT, style=ft.BorderStyle.NONE)
    else:
        leading = ft.Icon(ft.Icons.PERSON_ADD_ALT_1, size=16, color=ft.Colors.PRIMARY)
        text, colour, bgcolor = player.handle, None, None
        border = ft.BorderSide(1, ft.Colors.PRIMARY)
    if busy:
        leading = ft.ProgressRing(width=12, height=12, stroke_width=2)
        text = t("entry.working", name=player.handle)
    return leading, text, colour, bgcolor, border
