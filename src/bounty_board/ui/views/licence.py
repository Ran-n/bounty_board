#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/11 09:18:57.830075
Revised: 2026/11/15 02:47:41.983906

The licence screen, shown in place of the tabs until Bounty Board is licensed: the key field, what the licence
server said in the app's own words, a Check now button when the saved licence needs confirming online, and
who to ask for help. Also ``licence_lines``, the licence as the Settings tab shows it.
"""

import datetime as dt
import logging
from collections.abc import Callable

import flet as ft

from bounty_board.application.licence import LicenceCheckFailed
from bounty_board.application.ports.licence import LicenceStoreError
from bounty_board.application.services import AppServices
from bounty_board.domain.licence import LicenceKind, LicenceStatus, normalize_key
from bounty_board.i18n import format_date, t
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui, unexpected_text

logger = logging.getLogger("bounty_board.ui.views.licence")

SUPPORT_EMAIL = "ran.hash@proton.me"
KEY_HINT = "BRN-XXXX-XXXX-XXXX-XXXX"
OFFLINE_WARNING = dt.timedelta(days=5)
"""The Settings tab warns when the saved licence runs out within this, without an online check."""
CARD_WIDTH = 460


def status_text(status: LicenceStatus) -> str:
    """What to tell the user about ``status``, in the language in use."""
    kind = status.kind
    if kind is LicenceKind.EXPIRED and status.licence_expires_at is not None:
        return t("licence.status.expired_on", date=_date(status.licence_expires_at), email=SUPPORT_EMAIL)
    if kind is LicenceKind.RATE_LIMITED:
        minutes = max(1, round((status.retry_after or dt.timedelta(minutes=1)).total_seconds() / 60))
        return t("licence.status.rate_limited", minutes=minutes)
    return t(f"licence.status.{kind.value}", email=SUPPORT_EMAIL)


def _date(moment: dt.datetime) -> str:
    return format_date(moment.astimezone(), "date")


class LicenceScreen:
    def __init__(self, page: ft.Page, services: AppServices, on_licensed: Callable[[], None]) -> None:
        """``on_licensed`` runs on the UI loop once a key was activated or the saved licence confirmed."""
        self._page = page
        self._licence = services.licence
        self._on_licensed = on_licensed
        status = self._licence.status()
        self._key = ft.TextField(
            label=t("licence.key"),
            hint_text=KEY_HINT,
            autofocus=True,
            on_submit=self._activate,
            capitalization=ft.TextCapitalization.CHARACTERS,
            text_style=ft.TextStyle(font_family="Consolas", size=16),
            max_length=40,
            counter=ft.Text(""),
        )
        self._activate_button = ft.FilledButton(
            t("licence.activate"), icon=ft.Icons.KEY, on_click=self._activate, height=44
        )
        self._check_button = ft.OutlinedButton(
            t("licence.check_now"),
            icon=ft.Icons.REFRESH,
            on_click=self._check_now,
            visible=status.kind is LicenceKind.NEEDS_CHECK,
        )
        self._busy = ft.ProgressRing(width=18, height=18, stroke_width=2, visible=False)
        self._message = ft.Text(status_text(status), color=self._message_colour(status.kind))
        card = ft.Container(
            ft.Column(
                [
                    ft.Row([
                        ft.Icon(ft.Icons.KEY, size=28),
                        ft.Text("Bounty Board", size=22, weight=ft.FontWeight.BOLD),
                    ]),
                    ft.Text(t("licence.title"), size=16, weight=ft.FontWeight.W_600),
                    self._message,
                    self._key,
                    ft.Row([self._activate_button, self._check_button, self._busy], spacing=12),
                    ft.Text(t("licence.support", email=SUPPORT_EMAIL), size=12, color=tk.MUTED, selectable=True),
                ],
                spacing=14,
                tight=True,
            ),
            width=CARD_WIDTH,
            padding=28,
            border_radius=16,
            bgcolor=ft.Colors.SURFACE_CONTAINER_LOW,
            border=ft.Border.all(1, ft.Colors.OUTLINE_VARIANT),
        )
        self.control = ft.Container(card, expand=True, alignment=ft.Alignment.CENTER, padding=16)

    @staticmethod
    def _message_colour(kind: LicenceKind) -> str | None:
        return None if kind in (LicenceKind.NEEDS_ACTIVATION, LicenceKind.NEEDS_CHECK) else tk.color("danger")

    def _show(self, status: LicenceStatus) -> None:
        self._message.value = status_text(status)
        self._message.color = self._message_colour(status.kind)
        self._check_button.visible = status.kind is LicenceKind.NEEDS_CHECK

    def _set_busy(self, busy: bool) -> None:
        self._busy.visible = busy
        self._key.disabled = self._activate_button.disabled = self._check_button.disabled = busy
        self._page.update()

    def _activate(self, _e=None) -> None:
        typed = self._key.value or ""
        if normalize_key(typed) is None:  # said at once: no need to ask the server
            self._show(LicenceStatus(LicenceKind.INVALID_KEY))
            self._page.update()
            self._refocus()
            return
        self._set_busy(True)
        run_off_ui(
            self._page,
            "bounty-board-licence-activation",
            lambda: self._licence.activate(typed),
            self._finished(t("licence.save_failed", email=SUPPORT_EMAIL)),
            expected=(LicenceStoreError,),
            label="licence activation",
        )

    def _check_now(self, _e=None) -> None:
        self._set_busy(True)
        run_off_ui(
            self._page,
            "bounty-board-licence-check",
            self._licence.check,
            self._finished(t("licence.check_failed")),
            expected=(LicenceCheckFailed, LicenceStoreError),
            label="licence check",
        )

    def _finished(self, failed_text: str) -> Callable[[LicenceStatus | None, Exception | None], None]:
        def done(status: LicenceStatus | None, error: Exception | None) -> None:
            self._set_busy(False)
            if error is not None:
                expected = isinstance(error, LicenceCheckFailed | LicenceStoreError)
                self._message.value = failed_text if expected else unexpected_text(error)
                self._message.color = tk.color("danger")
            else:
                assert status is not None  # run_off_ui gives the status when there is no error
                if status.licensed:
                    self._on_licensed()
                    return
                self._show(status)
            self._page.update()
            self._refocus()

        return done

    def _refocus(self) -> None:
        """Back to the key field after an answer (Enter took the focus away), so a corrected key can be typed."""
        try:
            self._page.run_task(self._key.focus)
        except RuntimeError as ex:  # the window closed meanwhile
            logger.info("key field not focused: window already closed (%s)", ex)


def licence_lines(services: AppServices) -> list[ft.Control]:
    """The licence as the Settings tab shows it: active (and whether it's a test licence), until when, and how
    long it keeps working offline, with a warning when that is near."""
    status = services.licence.status()
    if not status.licensed:
        return [ft.Text(status_text(status), color=tk.color("danger"))]
    kind = t("licence.settings.test") if status.test else t("licence.settings.active")
    ends = (
        t("licence.settings.ends", date=_date(status.licence_expires_at))
        if status.licence_expires_at is not None
        else t("licence.settings.permanent")
    )
    lines: list[ft.Control] = [
        ft.Row([ft.Icon(ft.Icons.VERIFIED, color=tk.color("new"), size=18), ft.Text(f"{kind} · {ends}")], spacing=8)
    ]
    offline_until = status.offline_until
    if offline_until is not None:
        near = offline_until - services.licence.server_time() < OFFLINE_WARNING
        lines.append(
            ft.Text(
                t(
                    "licence.settings.offline_warning" if near else "licence.settings.offline",
                    date=_date(offline_until),
                ),
                size=12,
                color=tk.color("danger") if near else tk.MUTED,
            )
        )
    return lines
