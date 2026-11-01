#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 14:06:48.045616
Revised: 2026/11/01 17:05:17.182744

The TCG+ account controls at the top right of each player's card in the
Players tab: a pill saying who is signed in (with Sign out), or "Sign in to
TCG+" and "Use a token".

"Sign in to TCG+" opens the TCG+ sign-in window; once the player has signed in
there, the session token is read from it and the window closes. While it is
open the pill says so and offers Cancel, and the other players' Sign in
buttons are disabled (one window at a time). "Use a token" is the fallback:
a field, full width under the card's header, for the token copied by hand
from the TCG+ site. Tokens go to the OS credential store, never to a file.
"""

import logging
import threading
from collections.abc import Callable

import flet as ft

from bounty_board.application.failures import Source, failure_text
from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store_entries import Area, SignedOutError, SignInWindowError
from bounty_board.application.services import AppServices
from bounty_board.application.store_entries import AccountTakenError
from bounty_board.domain.players import Player
from bounty_board.domain.store_entries import TcgPlusAccount
from bounty_board.i18n import t
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui

logger = logging.getLogger("bounty_board.ui.views.player_account")
WINDOW_THREAD = "bounty-board-sign-in-window"
TOKEN_THREAD = "bounty-board-sign-in-token"


class AccountRows:
    def __init__(self, page: ft.Page, services: AppServices, rerender: Callable[[], None]) -> None:
        self._page = page
        self._s = services
        self._rerender = rerender
        self._token_open: set[int] = set()
        """Players whose token field is showing."""
        self._waiting: int | None = None
        """The player whose sign-in window is open."""

    def key(self, player: Player, account: TcgPlusAccount | None) -> tuple:
        """Everything the row shows, for the card cache."""
        return account, player.id in self._token_open, self._waiting

    def header_controls(self, player: Player, account: TcgPlusAccount | None) -> list[ft.Control]:
        """The account state for the top right of the player's card: a pill and its buttons."""
        if account is not None:
            return [
                _pill(ft.Icon(ft.Icons.VERIFIED_USER, size=16, color=ft.Colors.PRIMARY), _signed_in_text(account)),
                ft.TextButton(
                    t("players.tcg_plus.sign_out"), icon=ft.Icons.LOGOUT, on_click=lambda _: self._sign_out(player)
                ),
            ]
        if self._waiting == player.id:
            return [
                _pill(ft.ProgressRing(width=14, height=14, stroke_width=2), t("players.tcg_plus.waiting")),
                ft.TextButton(t("common.cancel"), icon=ft.Icons.CLOSE, on_click=lambda _: self._cancel_window()),
            ]
        return [
            ft.FilledTonalButton(
                t("players.tcg_plus.sign_in_header"),
                icon=ft.Icons.LOGIN,
                tooltip=t("players.tcg_plus.sign_in_tip"),
                disabled=self._waiting is not None,
                on_click=lambda _: self._open_window(player),
            ),
            ft.TextButton(
                t("players.tcg_plus.use_token"),
                icon=ft.Icons.KEY,
                tooltip=t("players.tcg_plus.use_token_tip"),
                style=ft.ButtonStyle(text_style=ft.TextStyle(size=12)),
                on_click=lambda _: self._toggle_token(player),
            ),
        ]

    def token_row(self, player: Player, account: TcgPlusAccount | None) -> ft.Control | None:
        """The token field, full width under the card's header, while "Use a token" is open and signed out."""
        if account is None and player.id in self._token_open:
            field = self._token_field(player)
            field.expand = True
            return ft.Row([field])
        return None

    # ------------------------------------------------------------- actions

    def _open_window(self, player: Player) -> None:
        if self._waiting is not None:
            return
        self._waiting = player.id
        self._token_open.discard(player.id)
        self._rerender()
        over = tk.app_area(self._page)
        threading.Thread(target=self._sign_in_with_window, args=(player, over), name=WINDOW_THREAD, daemon=True).start()

    def _sign_in_with_window(self, player: Player, over: Area | None) -> None:
        """Worker thread: waits for the sign-in window, then hands the outcome to the page's event loop."""
        account, problem = None, ""
        try:
            account = self._s.entries.sign_in_with_window(player.id, over)
        except SignInWindowError as ex:
            logger.warning("TCG+ sign-in window for player %d not shown: %s", player.id, ex)
            problem = t("players.tcg_plus.window_failed")
        except SignedOutError:
            problem = t("players.tcg_plus.token_refused")
        except AccountTakenError as ex:
            problem = self._taken_text(player, ex)
        except (SourceError, SecretVaultError) as ex:
            logger.warning("TCG+ sign-in of player %d failed: %s", player.id, ex)
            problem = t("players.tcg_plus.failed", error=failure_text(ex, Source.TCG_PLUS))
        except Exception as ex:  # a bug: logged in full, and Sign in works again instead of staying greyed out
            logger.exception("TCG+ sign-in of player %d failed", player.id)
            problem = t("players.tcg_plus.failed", error=failure_text(ex, Source.TCG_PLUS))

        async def show() -> None:
            self._waiting = None
            if problem:
                tk.show_message(self._page, problem, error=True)
            elif account is not None:
                tk.show_message(self._page, _done_text(player, account))
            self._rerender()

        try:
            self._page.run_task(show)
        except RuntimeError as ex:  # the window closed meanwhile
            logger.info("TCG+ sign-in of player %d not shown: window already closed (%s)", player.id, ex)

    def _cancel_window(self) -> None:
        self._s.entries.close_sign_in_window()  # the worker then clears the waiting state

    def _token_field(self, player: Player) -> ft.TextField:
        """The token field: the token is checked with TCG+ when Enter is pressed or focus leaves, on a thread of
        its own, the field dimmed meanwhile. Enter fires both events, and a token TCG+ turned down stays turned
        down until it is edited, so each token is sent once; one that failed for another reason (no connection)
        is sent again on the next Enter or blur."""
        field = ft.TextField(
            label=t("players.tcg_plus.token"),
            hint_text=t("players.tcg_plus.token_hint"),
            password=True,
            can_reveal_password=True,
            dense=True,
        )
        asked = {"token": "", "busy": False}

        def done(account: TcgPlusAccount | None, error: Exception | None) -> None:
            asked["busy"] = False
            field.disabled = False
            if error is not None:
                if not isinstance(error, (SignedOutError, AccountTakenError)):
                    asked["token"] = ""  # not turned down (offline, the vault): the same token can be tried again
                field.error = self._token_problem(player, error)
                field.update()
                return
            self._token_open.discard(player.id)
            tk.show_message(self._page, _done_text(player, account))
            self._rerender()

        def commit(_) -> None:
            token = field.value or ""
            if not token.strip() or asked["busy"] or token == asked["token"]:
                return
            asked["token"], asked["busy"] = token, True
            field.error, field.disabled = None, True
            field.update()
            run_off_ui(
                self._page,
                TOKEN_THREAD,
                lambda: self._s.entries.sign_in_with_token(player.id, token),
                done,
                expected=(SignedOutError, AccountTakenError, SourceError, SecretVaultError),
            )

        field.on_blur = commit
        field.on_submit = commit
        return field

    def _token_problem(self, player: Player, error: Exception) -> str:
        """Under the token field: why the token wasn't taken."""
        if isinstance(error, SignedOutError):
            return t("players.tcg_plus.token_refused")
        if isinstance(error, AccountTakenError):
            return self._taken_text(player, error)
        return t("players.tcg_plus.failed", error=failure_text(error, Source.TCG_PLUS))

    def _toggle_token(self, player: Player) -> None:
        self._token_open ^= {player.id}
        self._rerender()

    def _sign_out(self, player: Player) -> None:
        try:
            self._s.entries.sign_out(player.id)
        except SecretVaultError as ex:
            logger.error("signing player %d out of TCG+ failed: %s", player.id, ex)
            tk.show_message(self._page, t("settings.secret.save_failed"), error=True)
        self._rerender()

    def _taken_text(self, player: Player, ex: AccountTakenError) -> str:
        other = next((p.handle for p in self._s.players.all() if p.id == ex.player_id), "?")
        return t("players.tcg_plus.taken", other=other, player=player.handle)


def sign_in_window_look() -> dict[str, str]:
    """The TCG+ window's words and title-bar colours, in the current language and theme."""
    p = themes.active()
    return {
        "title": t("players.tcg_plus.window_title"),
        "visit_title": t("entry.window_title"),
        "loading": t("players.tcg_plus.loading"),
        "close": t("common.close"),
        "bg": p.surface,
        "fg": p.fg,
        "dim": p.fg_dim,
        "line": p.outline,
    }


def _pill(leading: ft.Control, text: str) -> ft.Container:
    """A rounded TCG+ badge: what the account is doing, at a glance."""
    return ft.Container(
        ft.Row(
            [
                leading,
                ft.Text(t("players.tcg_plus.pill", state=text), size=13, color=ft.Colors.ON_SECONDARY_CONTAINER),
            ],
            spacing=6,
            tight=True,
            vertical_alignment=ft.CrossAxisAlignment.CENTER,
        ),
        bgcolor=ft.Colors.SECONDARY_CONTAINER,
        border_radius=16,
        padding=ft.Padding.symmetric(horizontal=10, vertical=4),
    )


def _done_text(player: Player, account: TcgPlusAccount) -> str:
    return t("players.tcg_plus.done", player=player.handle, account=_signed_in_text(account))


def _signed_in_text(account: TcgPlusAccount) -> str:
    if account.player_name:
        return t("players.tcg_plus.signed_in", name=account.player_name)
    return t("players.tcg_plus.signed_in_unnamed")
