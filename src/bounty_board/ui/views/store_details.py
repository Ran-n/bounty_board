#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/19 12:45:12.928785
Revised: 2026/10/28 09:30:06.690721

A store event's full TCG+ page inside its card, shared by the Stores tab
and the Map tab's store panel, unfolding in two steps:

1. "Details": how many players are in, big, with a bar filling up towards
   the places; where the event stands (registration open, full, places
   left), how places are given, the registration window and the format.
2. "More details", inside that: the banner, team size, identity checks,
   the store's phone, the organiser's conditions and notes, the event's
   description and the changes TCG+ logged.

It is read from TCG+ on its own thread when opened (``StoreEventPages``
keeps it a few minutes), with "Refresh" to read it again. Which events have
their details open, and how far, is remembered between runs (the latest
``MAX_OPEN``), and read again on start.
"""

import logging
import threading
from collections.abc import Callable, Iterable

import flet as ft

from bounty_board.application.board import StoreEventView
from bounty_board.application.failures import Source, failure_text
from bounty_board.application.ports.site import SourceError
from bounty_board.application.services import AppServices
from bounty_board.domain.events import FieldChange
from bounty_board.domain.preferences import Settings
from bounty_board.domain.store_event_details import EventStatus, StoreEventDetails
from bounty_board.i18n import format_date, t, tn
from bounty_board.ui import toolkit as tk
from bounty_board.ui.views.event_bits import history_panel

logger = logging.getLogger("bounty_board.ui.views.store_details")

BANNER_HEIGHT = 96
ENTRANTS_WIDTH = 240
"""Width of the players-in count's bar."""
LABEL_WIDTH = 140
"""Fits the longest fact name, "Téléphone de la boutique" (fr: 135 px), on one line."""
FACT_NAMES = ("entry_method", "registration", "format", "team", "identity", "phone")
"""The ``details.*`` keys naming the facts in the label column."""
MAX_OPEN = 200
"""Open details remembered at most (the latest opened), so the saved list stays small."""
MAX_READING = 4
"""TCG+ pages read at once; the rest wait their turn (many details left open are read again on start)."""
STATUS_ROLES = {EventStatus.ACCEPTING: "new", EventStatus.DRAWN: "info", EventStatus.RUNNING: "soon"}
"""Badge colour of each status; the rest are plain."""

type Starter = Callable[..., None]
"""Runs a function with its arguments away from the UI (a thread in the app, inline in tests)."""

_reading = threading.BoundedSemaphore(MAX_READING)


def _on_thread(target: Callable[..., None], *args: object) -> None:
    def run() -> None:
        with _reading:
            target(*args)

    threading.Thread(target=run, name="bounty-board-store-event", daemon=True).start()


class EventDetails:
    def __init__(
        self, page: ft.Page, services: AppServices, rerender: Callable[[], None], start: Starter = _on_thread
    ) -> None:
        self._page = page
        self._s = services
        self._rerender = rerender
        self._start = start
        self._loading: set[int] = set()
        self._failed: dict[int, str] = {}
        """Why the last read of an event failed, until it is read again."""

    def is_open(self, event_id: int) -> bool:
        return event_id in self._s.settings.current.view.stores.open_details

    def shows_more(self, event_id: int) -> bool:
        """Whether the second step ("More details") is open too."""
        return self.is_open(event_id) and event_id in self._s.settings.current.view.stores.more_details

    def load_open(self, event_ids: Iterable[int]) -> None:
        """Start reading the open events' details that haven't been read (left open in the last run)."""
        for event_id in event_ids:
            idle = event_id not in self._loading and event_id not in self._failed
            if idle and self.is_open(event_id) and self._s.store_pages.last_read(event_id) is None:
                self._load(event_id)

    def key(self, v: StoreEventView) -> tuple:
        """Everything the details of a card show, for the card cache."""
        i = v.event.id
        if not self.is_open(i):
            return (False,)
        return (True, self.shows_more(i), i in self._loading, self._failed.get(i), self._s.store_pages.last_read(i))

    def button(self, v: StoreEventView) -> ft.TextButton:
        shown = self.is_open(v.event.id)
        return ft.TextButton(
            t("details.hide") if shown else t("details.show"),
            icon=ft.Icons.EXPAND_LESS if shown else ft.Icons.INFO_OUTLINE,
            tooltip=t("details.tip"),
            disabled=v.removed_at is not None,
            on_click=lambda _: self.toggle(v.event.id),
        )

    def panel(self, v: StoreEventView) -> list[ft.Control]:
        """The open details of a card; nothing when they are closed."""
        i = v.event.id
        if not self.is_open(i):
            return []
        details = self._s.store_pages.last_read(i)
        loading, problem = i in self._loading, self._failed.get(i)
        body: list[ft.Control] = []
        if problem is not None:
            body.append(self._problem(i, problem))
        if details is not None:
            body += _summary(details)
            body.append(self._footer(i, details, loading))
            if self.shows_more(i):
                body += self._more(v, details)
        elif loading:
            body.append(_working(t("details.loading")))
        return [
            ft.Container(
                content=ft.Column(body, spacing=8),
                bgcolor=ft.Colors.SURFACE_CONTAINER_HIGHEST,
                border_radius=8,
                padding=10,
                margin=ft.Margin.only(top=4),
            )
        ]

    # ------------------------------------------------------------- actions

    def toggle(self, event_id: int) -> None:
        """Open the first step, or close the details altogether."""
        opening = not self.is_open(event_id)

        def change(s: Settings) -> None:
            f = s.view.stores
            f.open_details = _latest([*f.open_details, event_id] if opening else _without(f.open_details, event_id))
            f.more_details = _without(f.more_details, event_id)

        self._s.settings.update(change)
        if opening:
            self._load(event_id)
        self._rerender()

    def toggle_more(self, event_id: int) -> None:
        """Open or close the second step."""
        more = not self.shows_more(event_id)

        def change(s: Settings) -> None:
            f = s.view.stores
            f.more_details = _latest([*f.more_details, event_id] if more else _without(f.more_details, event_id))

        self._s.settings.update(change)
        self._rerender()

    def _refresh(self, event_id: int) -> None:
        self._load(event_id, fresh=True)
        self._rerender()

    def _load(self, event_id: int, fresh: bool = False) -> None:
        self._loading.add(event_id)
        self._failed.pop(event_id, None)
        self._start(self._read, event_id, fresh)

    def _read(self, event_id: int, fresh: bool) -> None:
        """Away from the UI: reads the event, then hands the result to the page's event loop."""
        problem = None
        try:
            self._s.store_pages.read(event_id, fresh)
        except SourceError as ex:
            logger.info("details of TCG+ event %d not read: %s", event_id, ex)
            problem = failure_text(ex, Source.TCG_PLUS)
        except Exception as ex:  # a bug: logged in full, and the panel says so instead of reading forever
            logger.exception("details of TCG+ event %d failed", event_id)
            problem = failure_text(ex, Source.TCG_PLUS)

        async def show() -> None:
            self._loading.discard(event_id)
            if problem is not None:
                self._failed[event_id] = problem
            self._rerender()

        try:
            self._page.run_task(show)
        except RuntimeError as ex:  # the window closed meanwhile
            logger.info("details of TCG+ event %d not shown: window already closed (%s)", event_id, ex)

    # ------------------------------------------------------------- pieces

    def _more(self, v: StoreEventView, d: StoreEventDetails) -> list[ft.Control]:
        """The second step: everything else TCG+ shows."""
        out: list[ft.Control] = [ft.Divider(height=1)]
        if d.banner_url:
            out.append(self._banner(d.banner_url, v.event.series))
        rows = [
            (t("details.team"), t("details.team_of", count=d.team_size) if d.team_size > 1 else ""),
            (t("details.identity"), t("details.identity_needed") if d.identity_check else ""),
            (t("details.phone"), d.phone),
        ]
        out += [_fact(name, value) for name, value in rows if value]
        for heading, text in (
            (t("details.conditions"), d.conditions),
            (t("details.notes"), d.notes),
            (t("details.about"), d.description),
        ):
            if text:
                out.append(_paragraph(heading, text))
        if d.changes:
            logged = [(c.at, FieldChange(c.field, c.old, c.new)) for c in d.changes]
            out.append(ft.Column([_heading(t("details.changes")), history_panel(logged)], spacing=0))
        return out

    def _banner(self, url: str, caption: str) -> ft.Control:
        return ft.Container(
            content=ft.Image(src=url, height=BANNER_HEIGHT, fit=ft.BoxFit.CONTAIN, border_radius=6),
            tooltip=t("prizes.view_bigger"),
            on_click=lambda _: tk.show_picture(self._page, self._s.browsers, url, caption, url),
            ink=True,
            border_radius=6,
            alignment=ft.Alignment.CENTER_LEFT,
        )

    def _problem(self, event_id: int, problem: str) -> ft.Row:
        return ft.Row(
            [
                ft.Icon(ft.Icons.ERROR_OUTLINE, size=16, color=tk.color("danger")),
                ft.Text(t("details.failed", error=problem), size=12, selectable=True, expand=True),
                ft.TextButton(t("details.retry"), icon=ft.Icons.REFRESH, on_click=lambda _: self._refresh(event_id)),
            ],
            spacing=6,
            vertical_alignment=ft.CrossAxisAlignment.CENTER,
        )

    def _footer(self, event_id: int, d: StoreEventDetails, loading: bool) -> ft.Column:
        """ "More details" and "Refresh", with when it was read below them."""
        when = format_date(d.read_at.astimezone(), "day_month_time") if d.read_at else ""
        more = self.shows_more(event_id)
        parts: list[ft.Control] = [
            ft.TextButton(
                t("details.less") if more else t("details.more"),
                icon=ft.Icons.UNFOLD_LESS if more else ft.Icons.UNFOLD_MORE,
                tooltip=t("details.more_tip"),
                on_click=lambda _: self.toggle_more(event_id),
            ),
            ft.Container(expand=True),
        ]
        if loading:
            parts.append(ft.ProgressRing(width=12, height=12, stroke_width=2))
        parts.append(
            ft.TextButton(
                t("details.refresh"),
                icon=ft.Icons.REFRESH,
                tooltip=t("details.refresh_tip"),
                disabled=loading,
                on_click=lambda _: self._refresh(event_id),
            )
        )
        return ft.Column(
            [
                ft.Row(parts, spacing=6, vertical_alignment=ft.CrossAxisAlignment.CENTER),
                ft.Text(t("details.read_at", when=when), size=11, color=tk.MUTED),
            ],
            spacing=0,
        )


def _latest(event_ids: list[int]) -> list[int]:
    return list(dict.fromkeys(event_ids))[-MAX_OPEN:]


def _without(event_ids: list[int], event_id: int) -> list[int]:
    return [i for i in event_ids if i != event_id]


def _summary(d: StoreEventDetails) -> list[ft.Control]:
    """The first step: players in, where the event stands, and the facts that decide whether to go."""
    head = ft.Row(
        [_entrants(d), ft.Row(_status_badges(d), spacing=6, wrap=True, tight=True)],
        spacing=16,
        wrap=True,
        vertical_alignment=ft.CrossAxisAlignment.CENTER,
    )
    rows = [
        (t("details.entry_method"), _entry_method(d)),
        (t("details.registration"), _registration(d)),
        (t("details.format"), ", ".join(d.formats)),
    ]
    return [head, *(_fact(name, value) for name, value in rows if value)]


def _status_badges(d: StoreEventDetails) -> list[ft.Control]:
    out: list[ft.Control] = (
        []
        if d.status is EventStatus.UNKNOWN
        else [tk.badge(t(f"details.status.{d.status}"), STATUS_ROLES.get(d.status))]
    )
    if d.full:
        out.append(tk.badge(t("details.full"), "removed"))
    left = d.places_left
    if left:
        out.append(tk.badge(tn("details.places_left", left), "info"))
    return out


def _entrants(d: StoreEventDetails) -> ft.Column:
    """The players-in count, big, out of the places when the store shows them, over a bar that fills up."""
    colour = tk.color("removed" if d.full else "new")
    count: list[ft.Control] = [ft.Text(str(d.applicants), size=30, weight=ft.FontWeight.BOLD, color=colour)]
    if d.capacity is not None:
        count.append(ft.Text(f"/ {d.capacity}", size=18, weight=ft.FontWeight.W_600, color=tk.MUTED))
    count.append(ft.Text(t("details.players_in"), size=13, color=tk.MUTED))
    parts: list[ft.Control] = [ft.Row(count, spacing=6, vertical_alignment=ft.CrossAxisAlignment.END, tight=True)]
    if d.capacity is not None:
        parts.append(
            ft.ProgressBar(
                value=min(d.applicants / d.capacity, 1.0),
                color=colour,
                bgcolor=ft.Colors.OUTLINE_VARIANT,
                bar_height=8,
                border_radius=4,
                width=ENTRANTS_WIDTH,
            )
        )
    return ft.Column(parts, spacing=4, tight=True)


def _entry_method(d: StoreEventDetails) -> str:
    if d.at_store_only:
        return t("details.at_store")
    return t("details.lottery") if d.lottery else t("details.first_come")


def _registration(d: StoreEventDetails) -> str:
    parts = []
    if d.registration_opens_at is not None:
        parts.append(t("details.opens", when=format_date(d.registration_opens_at.astimezone(), "day_month_time")))
    if d.registration_closes_at is not None:
        parts.append(t("details.closes", when=format_date(d.registration_closes_at.astimezone(), "day_month_time")))
    return " · ".join(parts)


def _fact(name: str, value: str) -> ft.Row:
    return ft.Row(
        [
            ft.Text(name, size=12, color=tk.MUTED, width=LABEL_WIDTH),
            ft.Text(value, size=12, selectable=True, expand=True),
        ],
        spacing=8,
        vertical_alignment=ft.CrossAxisAlignment.START,
    )


def _heading(text: str) -> ft.Text:
    return ft.Text(text, size=12, weight=ft.FontWeight.W_600)


def _paragraph(heading: str, text: str) -> ft.Column:
    return ft.Column([_heading(heading), ft.Text(text, size=12, selectable=True)], spacing=2)


def _working(text: str) -> ft.Row:
    return ft.Row(
        [ft.ProgressRing(width=14, height=14, stroke_width=2), ft.Text(text, size=12, color=tk.MUTED)],
        spacing=8,
        vertical_alignment=ft.CrossAxisAlignment.CENTER,
    )
