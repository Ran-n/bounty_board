#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.062215
Revised: 2026/11/15 21:50:47.281748

All events tab: every event page from the official list, as cards, in one
of two orders: soon to happen (coming up, soonest first; then on now, ending
soonest first; then over and undated) or recently published (newest first
seen first, then the site's own order). Level chips (local store, Official
Shop, regional, major, convention, other) narrow the list. The order, levels,
search and "Show removed" are remembered between runs.
"""

import datetime as dt

import flet as ft

from bounty_board.application.board import RECENT
from bounty_board.application.clock import local_date
from bounty_board.application.services import AppServices
from bounty_board.domain.dates import Period, parse_period
from bounty_board.domain.events import EVENT_LEVELS, event_level
from bounty_board.domain.preferences import Settings
from bounty_board.domain.tracking import TrackedPage
from bounty_board.domain.view_state import EVENT_ORDERS
from bounty_board.i18n import t
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.formatting import local_stamp
from bounty_board.ui.loader import ViewLoader
from bounty_board.ui.views.card_cache import CardCache
from bounty_board.ui.views.chip_filter import ChipFilter
from bounty_board.ui.views.list_controls import OrderButton, search_field

ORDER_ICONS = {"soon": ft.Icons.EVENT_OUTLINED, "published": ft.Icons.NEW_RELEASES_OUTLINED}


class EventsView:
    def __init__(self, page: ft.Page, services: AppServices) -> None:
        self._page = page
        self._s = services
        self._pages: list[TrackedPage] = []
        self._cards: CardCache[ft.Control] = CardCache()
        self._loader = ViewLoader(page, "the events", self._read, self._show)
        saved = services.settings.current.view.events
        self._search = search_field(t("events.search"), saved.query, self._changed, self._save)
        self._removed = ft.Switch(label=t("filter.show_removed"), value=saved.show_removed, on_change=self._toggled)
        self._order = OrderButton("events", EVENT_ORDERS, ORDER_ICONS, saved.order, self._order_changed)
        self._levels = ChipFilter(saved.levels, self._filtered, lambda level: t(f"events.level_{level}"))
        self._list = ft.Column(scroll=ft.ScrollMode.AUTO, expand=True, spacing=10, controls=[tk.loading_state()])
        self.control = ft.Column(
            [
                ft.Row([self._search, self._order.control, self._removed]),
                # The chips wrap inside their own row; an expanding child in a wrapping row can't be laid out.
                ft.Row([ft.Container(self._levels.control, expand=True)]),
                self._list,
            ],
            expand=True,
            spacing=10,
        )

    def refresh(self) -> None:
        """Read the event pages again on a worker; the list keeps what it shows until they arrive."""
        self._loader.request(None)

    def _read(self, _: None) -> list[TrackedPage]:
        return self._s.board.pages()

    def _show(self, pages: list[TrackedPage]) -> None:
        self._pages = pages
        present = {event_level(p.page) for p in self._pages}
        self._levels.set_options([level for level in EVENT_LEVELS if level in present])
        self._render()
        self._page.update()

    def _order_changed(self) -> None:
        self._save()
        self._changed(None)

    def visible(self, today: dt.date) -> list[tuple[str, list[TrackedPage]]]:
        """The event pages shown, as titled groups in the order picked; removed ones last, latest gone first."""
        needle = (self._search.value or "").strip().casefold()
        picked = self._levels.selected
        shown = [
            p
            for p in self._pages
            if (self._removed.value or p.removed_at is None)
            and event_level(p.page) in picked
            and (not needle or needle in f"{p.page.title} {p.page.kind} {p.page.period}".casefold())
        ]
        listed = [p for p in shown if p.removed_at is None]
        gone = [(p, p.removed_at) for p in shown if p.removed_at is not None]
        removed = [p for p, _ in sorted(gone, key=lambda pair: pair[1], reverse=True)]
        if self._order.order == "published":
            # Stable: pages first seen together keep the order the site lists them in.
            newest = sorted(listed, key=lambda p: -p.first_seen.timestamp())
            return [(t("events.recently_published"), newest), (t("events.removed"), removed)]
        return [*_by_date(listed, today), (t("events.removed"), removed)]

    def _render(self) -> None:
        if not self._loader.loaded:  # the loading state stays until the first read is shown
            return
        now = self._s.board.now()
        groups = self.visible(local_date(now))
        if not any(group for _, group in groups):
            text = t("events.empty") if not self._pages else t("events.no_match")
            # In a ResponsiveRow, as on the other tabs, so it is centred across the full width.
            self._list.controls = [ft.ResponsiveRow([ft.Container(tk.empty_state(text), col=12)])]
            return
        theme = themes.active()
        controls: list[ft.Control] = []
        for title, group in groups:
            if group:
                cards = [
                    self._cards.get(
                        (p, theme, now - p.first_seen <= RECENT, _recently_changed(p, now)),
                        lambda p=p: self._card(p, now),
                    )
                    for p in group
                ]
                grid = ft.ResponsiveRow(cards, spacing=10, run_spacing=10)
                controls += [tk.section_title(f"{title} · {len(group)}"), grid]
        self._list.controls = controls
        self._cards.done()

    def _card(self, tracked: TrackedPage, now) -> ft.OutlinedButton:
        page = tracked.page
        badges: list[ft.Control] = []
        if tracked.removed_at is not None:
            badges.append(
                tk.badge(t("badge.removed"), "removed", t("badge.gone_since", when=local_stamp(tracked.removed_at)))
            )
        if now - tracked.first_seen <= RECENT:
            badges.append(tk.badge(t("badge.new"), "new", t("badge.first_seen", when=local_stamp(tracked.first_seen))))
        if tracked.last_changed_at is not None and _recently_changed(tracked, now):
            badges.append(
                tk.badge(
                    t("badge.changed"), "changed", t("badge.changed_at", when=local_stamp(tracked.last_changed_at))
                )
            )
        badges += [tk.badge(kind.strip()) for kind in page.kind.split(",") if kind.strip()]
        return tk.plain_button(
            ft.Column(
                [
                    ft.Row(badges, spacing=6, wrap=True),
                    ft.Text(page.title, weight=ft.FontWeight.W_600, size=15),
                    ft.Text(page.period, size=13, color=tk.MUTED),
                ],
                spacing=4,
            ),
            lambda _, url=page.url: tk.open_url(self._page, self._s.browsers, url),
            page.url,
            bgcolor=ft.Colors.SURFACE_CONTAINER_LOW,
            side=tk.CARD_EDGE,
            radius=12,
            padding=14,
            col={"xs": 12, "md": 6, "xl": 4},
            opacity=0.5 if tracked.removed_at is not None else 1.0,
        )

    def save_into(self, s: Settings) -> None:
        s.view.events.query = self._search.value or ""
        s.view.events.show_removed = bool(self._removed.value)
        s.view.events.order = self._order.order
        s.view.events.levels = self._levels.saved

    def _save(self) -> None:
        tk.save_settings(self._page, self._s.settings, self.save_into)

    def _filtered(self) -> None:
        self._save()
        self._changed(None)

    def _toggled(self, e) -> None:
        self._save()
        self._changed(e)

    def _changed(self, _) -> None:
        self._render()
        self._page.update()


def _by_date(pages: list[TrackedPage], today: dt.date) -> list[tuple[str, list[TrackedPage]]]:
    """Coming up (soonest first), on now (ending soonest first, open-ended last), over (latest first), no date."""
    periods = {p.page.url: parse_period(p.page.period) for p in pages}
    dated = [(p, period) for p in pages if (period := periods[p.page.url]) is not None]
    coming = sorted((x for x in dated if x[1].start > today), key=lambda x: x[1].start)
    on_now = sorted(
        (x for x in dated if x[1].start <= today and not x[1].has_ended(today)),
        key=lambda x: (_end(x[1]), x[1].start),
    )
    over = sorted((x for x in dated if x[1].has_ended(today)), key=lambda x: _end(x[1]), reverse=True)
    return [
        (t("events.coming_up"), [p for p, _ in coming]),
        (t("events.on_now"), [p for p, _ in on_now]),
        (t("events.over"), [p for p, _ in over]),
        (t("events.no_date"), [p for p in pages if periods[p.page.url] is None]),
    ]


def _end(period: Period) -> dt.date:
    """Open-ended periods sort as ending last."""
    return period.end or dt.date.max


def _recently_changed(tracked: TrackedPage, now: dt.datetime) -> bool:
    return tracked.last_changed_at is not None and now - tracked.last_changed_at <= RECENT
