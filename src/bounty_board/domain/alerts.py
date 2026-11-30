#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.950723
Revised: 2026/11/21 18:34:23.391735

Alerts: what the watcher has to tell the user, before any channel formats it.
Written in the language in use when the alert is made; the notification log
keeps that text as it was sent.
"""

import datetime as dt
from collections.abc import Sequence
from dataclasses import dataclass, replace
from enum import StrEnum

from bounty_board.domain import products, store_events
from bounty_board.domain.dates import parse_period
from bounty_board.domain.events import REGIONAL, EventPage, FieldChange, Regional, city_of
from bounty_board.domain.products import Product, category_label
from bounty_board.domain.store_events import StoreEvent, fee_text
from bounty_board.i18n import format_date, label, t, tn


def field_label(name: str) -> str:
    """Display name of a tracked field (``date_text`` → "Date")."""
    return label("field", name)


def change_line(c: FieldChange) -> str:
    """One field change as "Field: old → new", values in the language in use."""
    empty = t("alert.empty")
    shown = products.shown_value if c.field in products.PRODUCT_FIELDS else store_events.shown_value
    old, new = shown(c.field, c.old), shown(c.field, c.new)
    return t("alert.change", field=field_label(c.field), old=old or empty, new=new or empty)


class AlertKind(StrEnum):
    NEW_EVENT = "new_event"
    EVENT_CHANGED = "event_changed"
    EVENT_REMOVED = "event_removed"
    NEW_REGIONAL = "new_regional"
    REGIONAL_CHANGED = "regional_changed"
    REGIONAL_REMOVED = "regional_removed"
    REMINDER = "reminder"
    REGISTRATION_OPENING = "registration_opening"
    NEW_STORE_EVENT = "new_store_event"
    STORE_EVENT_CHANGED = "store_event_changed"
    STORE_EVENT_CANCELLED = "store_event_cancelled"
    STORE_EVENT_REMOVED = "store_event_removed"
    STORE_REMINDER = "store_reminder"
    STORE_REGISTRATION_OPENING = "store_registration_opening"
    AUTO_ENTRY = "auto_entry"
    NEW_PRODUCT = "new_product"
    PRODUCT_CHANGED = "product_changed"
    PRODUCT_RELEASE_SOON = "product_release_soon"
    PRODUCT_RELEASED = "product_released"
    SUMMARY = "summary"
    SITE_WARNING = "site_warning"
    TEST = "test"


@dataclass(frozen=True, slots=True)
class Alert:
    kind: AlertKind
    headline: str
    detail: str
    link: str = ""
    regional_id: int | None = None
    page_url: str | None = None
    store_event_id: int | None = None
    product_id: int | None = None
    image: str = ""
    """URL of a picture of what the alert is about (a product's; a tournament page's prize, filled in by
    ``AlertPictures``); empty when there is none."""
    player_ids: tuple[int, ...] = ()
    """Players the alert is about besides the events they're in: those armed for an ``AUTO_ENTRY``. Not logged."""


def new_event(page: EventPage, locations: Sequence[str] | None) -> Alert:
    """``locations`` are the venues the page itself names (the event list doesn't); ``None`` when it couldn't be read.

    An unknown location is said outright, never left out, so a page the app can't read doesn't pass unnoticed.
    """
    headline = t("alert.new_event_headline", title=page.title, period=page.period)
    if locations is None:
        lines = ["  " + t("alert.line.location", value=t("alert.location_unread"))]
    elif not locations:
        lines = ["  " + t("alert.line.location", value=t("alert.location_missing"))]
    elif len(locations) == 1:
        headline = t("alert.with_place", text=headline, place=city_of(locations[0]))
        lines = ["  " + t("alert.line.location", value=locations[0])]
    else:
        headline = t("alert.with_place", text=headline, place=tn("alert.locations", len(locations)))
        lines = ["  " + t("alert.line.locations")] + [f"    {venue}" for venue in locations]
    return Alert(
        AlertKind.NEW_EVENT,
        headline,
        _page_detail(t("alert.label.new_event"), page, lines),
        page.url,
        page_url=page.url,
    )


def event_changed(page: EventPage, changes: tuple[FieldChange, ...]) -> Alert:
    detail = _page_detail(t("alert.label.event_changed"), page) + "\n" + _changes_text(changes)
    headline = t("alert.changed_headline", title=page.title)
    return Alert(AlertKind.EVENT_CHANGED, headline, detail, page.url, page_url=page.url)


def event_removed(page: EventPage, today: dt.date) -> Alert:
    """Said as ENDED when the page's period is over by ``today``, the usual reason a page leaves the list."""
    ended = ended_on(page.period, today)
    if ended:
        headline, heading = t("alert.ended_headline", title=page.title), t("alert.label.event_ended")
        why = t("alert.ended_why", date=format_date(ended, "date"))
    else:
        headline, heading = t("alert.removed_headline", title=page.title), t("alert.label.event_removed")
        why = t("alert.removed_why.event")
    alert = Alert(AlertKind.EVENT_REMOVED, headline, _page_detail(heading, page), page.url, page_url=page.url)
    return _explained(alert, why)


def new_regional(regional_id: int, r: Regional, tournament: str = REGIONAL) -> Alert:
    heading = t("alert.label.new_tournament", type=tournament.upper())
    return _regional_alert(AlertKind.NEW_REGIONAL, heading, regional_id, r, tournament)


def regional_changed(
    regional_id: int, r: Regional, changes: tuple[FieldChange, ...], restored: bool, tournament: str = REGIONAL
) -> Alert:
    heading = t("alert.label.back") if restored else t("alert.label.tournament_changed", type=tournament.upper())
    alert = _regional_alert(AlertKind.REGIONAL_CHANGED, heading, regional_id, r, tournament)
    if changes:
        alert = Alert(alert.kind, alert.headline, alert.detail + "\n" + _changes_text(changes), alert.link, regional_id)
    return alert


def regional_removed(regional_id: int, r: Regional, today: dt.date, tournament: str = REGIONAL) -> Alert:
    """Said as ENDED when its dates are over by ``today``; otherwise REMOVED, with what that can mean."""
    ended = ended_on(r.date_text, today)
    if ended:
        heading = t("alert.label.tournament_ended", type=tournament.upper())
        why = t("alert.ended_why", date=format_date(ended, "date"))
    else:
        heading = t("alert.label.tournament_removed", type=tournament.upper())
        why = t("alert.removed_why.tournament")
    return _explained(_regional_alert(AlertKind.REGIONAL_REMOVED, heading, regional_id, r, tournament), why)


def reminder(regional_id: int, r: Regional, days_left: int, tournament: str = REGIONAL) -> Alert:
    return _regional_alert(AlertKind.REMINDER, t("alert.label.soon", when=_when(days_left)), regional_id, r, tournament)


def registration_opening(regional_id: int, r: Regional, opens_at: dt.datetime, tournament: str = REGIONAL) -> Alert:
    heading = t("alert.label.registration_opens", when=format_date(opens_at.astimezone(), "day_month_time"))
    return _regional_alert(AlertKind.REGISTRATION_OPENING, heading, regional_id, r, tournament)


def new_store_event(e: StoreEvent) -> Alert:
    return _store_alert(AlertKind.NEW_STORE_EVENT, t("alert.label.new_store_event"), e)


def store_event_changed(e: StoreEvent, changes: tuple[FieldChange, ...], restored: bool) -> Alert:
    if e.cancelled and any(c.field == "cancelled" for c in changes):
        return _store_alert(AlertKind.STORE_EVENT_CANCELLED, t("alert.label.cancelled"), e)
    heading = t("alert.label.back") if restored else t("alert.label.changed")
    alert = _store_alert(AlertKind.STORE_EVENT_CHANGED, heading, e)
    if not changes:
        return alert
    detail = alert.detail + "\n" + _changes_text(changes)
    return Alert(alert.kind, alert.headline, detail, alert.link, store_event_id=e.id)


def store_event_removed(e: StoreEvent) -> Alert:
    alert = _store_alert(AlertKind.STORE_EVENT_REMOVED, t("alert.label.removed"), e)
    return _explained(alert, t("alert.removed_why.store_event"))


def store_reminder(e: StoreEvent, days_left: int) -> Alert:
    return _store_alert(AlertKind.STORE_REMINDER, t("alert.label.soon", when=_when(days_left)), e)


def store_registration_opening(e: StoreEvent) -> Alert:
    opens = e.registration_opens_at
    if opens:
        heading = t("alert.label.registration_opens", when=format_date(opens.astimezone(), "day_month_time"))
    else:
        heading = t("alert.label.registration_open")
    return _store_alert(AlertKind.STORE_REGISTRATION_OPENING, heading, e)


def auto_entry(e: StoreEvent, lines: Sequence[str], player_ids: Sequence[int], late: bool = False) -> Alert:
    """How the automatic entry of the armed players went, one line each; ``late`` when the app wasn't running at
    the opening and entered them when it was back."""
    alert = _store_alert(AlertKind.AUTO_ENTRY, t("alert.label.auto_entry"), e)
    said = [*(["  " + t("entry.auto_late")] if late else []), *("  " + line for line in lines)]
    return replace(alert, detail="\n".join([alert.detail, *said]), player_ids=tuple(player_ids))


def new_product(p: Product) -> Alert:
    return _product_alert(AlertKind.NEW_PRODUCT, t("alert.label.new_product"), p)


def product_changed(p: Product, changes: tuple[FieldChange, ...]) -> Alert:
    alert = _product_alert(AlertKind.PRODUCT_CHANGED, t("alert.label.product_changed"), p)
    return replace(alert, detail=alert.detail + "\n" + _changes_text(changes))


def product_release_soon(product_id: int, p: Product, days_left: int) -> Alert:
    heading = t("alert.label.soon", when=_when(days_left))
    return _product_alert(AlertKind.PRODUCT_RELEASE_SOON, heading, p, product_id)


def product_released(product_id: int, p: Product) -> Alert:
    return _product_alert(AlertKind.PRODUCT_RELEASED, t("alert.label.released"), p, product_id)


def summary(pages: list[EventPage], upcoming: list[tuple[Regional, str]]) -> Alert:
    """First-run message; ``upcoming`` pairs each tournament with its type."""
    lines = [t("alert.summary.intro"), ""]
    lines += [f"  {r.date_text:<24} {kind:<18} {r.venue}  ({r.organizer})" for r, kind in upcoming] or [
        "  " + t("alert.summary.none")
    ]
    lines += ["", t("alert.summary.pages")] + [f"  {p.title} - {p.period}" for p in pages]
    headline = t(
        "alert.summary.headline",
        events=tn("alert.summary.events", len(pages)),
        tournaments=tn("alert.summary.tournaments", len(upcoming)),
    )
    return Alert(AlertKind.SUMMARY, headline, "\n".join(lines))


def site_warning(problem: str) -> Alert:
    return Alert(AlertKind.SITE_WARNING, t("alert.site_warning"), problem)


def missed_venues(page_title: str, page_url: str, missed: int) -> Alert:
    """A tournament page names venues the app couldn't turn into events: its layout is new to the parser."""
    venues = tn("alert.missed.venues", missed)
    detail = t("alert.missed.detail", title=page_title, venues=venues, url=page_url)
    headline = t("alert.missed.headline", venues=venues, title=page_title)
    return Alert(AlertKind.SITE_WARNING, headline, detail, page_url, page_url=page_url)


def test() -> Alert:
    return Alert(AlertKind.TEST, t("alert.test_headline"), t("alert.test_detail"))


def _regional_alert(kind: AlertKind, heading: str, regional_id: int, r: Regional, tournament: str) -> Alert:
    lines = [
        f"{heading} [{r.region}] {tournament} - {r.organizer}",
        "  " + t("alert.line.date", value=r.date_text),
        "  " + t("alert.line.venue", value=r.venue),
    ]
    if r.registration_note:
        lines.append("  " + t("alert.line.note", value=r.registration_note))
    lines += ["  " + t("alert.line.registration", value=r.link), "  " + t("alert.line.info", value=r.page_url)]
    headline = f"{heading}: {r.date_text} - {city_of(r.venue)}"
    return Alert(kind, headline, "\n".join(lines), r.link, regional_id)


def _store_alert(kind: AlertKind, heading: str, e: StoreEvent) -> Alert:
    fee = fee_text(e.entry_fee)
    lines = [
        f"{heading}: {e.store_name} - {e.series}",
        "  " + t("alert.line.when", value=format_date(e.starts_at, "weekday_date_time")),
        "  " + t("alert.line.where", value=e.address),
    ]
    if fee:
        lines.append("  " + t("alert.line.entry", value=fee))
    if e.capacity is not None:
        places = str(e.capacity) + (" " + t("alert.lottery_note") if e.lottery else "")
        lines.append("  " + t("alert.line.places", value=places))
    if e.registration_opens_at is not None:
        opens = format_date(e.registration_opens_at.astimezone(), "day_month_time")
        lines.append("  " + t("alert.line.registration_opens", value=opens))
    lines.append(f"  TCG+: {e.link}")
    headline = f"{heading}: {e.store_name} {format_date(e.starts_at, 'day_month_time')}"
    return Alert(kind, headline, "\n".join(lines), e.link, store_event_id=e.id)


def _product_alert(kind: AlertKind, heading: str, p: Product, product_id: int | None = None) -> Alert:
    release = format_date(p.release_date, "date") if p.release_date else t("alert.release_unknown")
    lines = [
        f"{heading}: {p.title}",
        "  " + t("alert.line.type", value=category_label(p.category)),
        "  " + t("alert.line.release", value=release),
    ]
    if p.price:
        lines.append("  " + t("alert.line.price", value=p.price))
    if p.tags:
        lines.append("  " + t("alert.line.sold_at", value=", ".join(p.tags)))
    lines.append(f"  {p.link}")
    headline = t("alert.with_place", text=f"{heading}: {p.title}", place=release)
    return Alert(kind, headline, "\n".join(lines), p.link, product_id=product_id, image=p.image)


def _when(days_left: int) -> str:
    """How far off a day is: "TODAY", "TOMORROW" or "in 3d"."""
    if days_left == 0:
        return t("alert.today")
    if days_left == 1:
        return t("alert.tomorrow")
    return t("alert.in_days", days=days_left)


def _page_detail(heading: str, page: EventPage, extra: Sequence[str] = ()) -> str:
    """``extra`` holds whole indented lines, shown before the URL."""
    lines = [
        f"{heading}: {page.title}",
        "  " + t("alert.line.type", value=page.kind),
        "  " + t("alert.line.period", value=page.period),
        *extra,
        f"  {page.url}",
    ]
    return "\n".join(lines)


def ended_on(dates: str, today: dt.date) -> dt.date | None:
    """Last day of ``dates`` when it is before ``today``; ``None`` if still running (its last day is still on),
    open-ended or unreadable.

    To the month when the text names no days ("Sep – Oct, 2026", as event pages often say): those pages used to
    be reported as removed, behind the removals switch, when they had simply ended."""
    period = parse_period(dates)
    return period.end if period and period.has_ended(today) else None


def _explained(alert: Alert, why: str) -> Alert:
    """``alert`` with ``why`` (what the alert means for the user) as the line after its heading."""
    heading, _, rest = alert.detail.partition("\n")
    return replace(alert, detail="\n".join([heading, "  " + why, rest]))


def _changes_text(changes: tuple[FieldChange, ...]) -> str:
    return "\n".join("  " + change_line(c) for c in changes)
