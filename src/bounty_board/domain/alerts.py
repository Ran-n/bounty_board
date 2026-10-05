#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:27.950723
Revised: 2026/10/05 11:14:42.381151

Alerts: what the watcher has to tell the user, before any channel formats it.
"""

import datetime as dt
from dataclasses import dataclass
from enum import StrEnum

from bounty_board.domain.events import REGIONAL, EventPage, FieldChange, Regional, city_of

FIELD_LABELS = {
    "date_text": "Date",
    "venue": "Venue",
    "link": "Registration link",
    "region": "Region",
    "registration_note": "Registration note",
    "title": "Title",
    "kind": "Type",
    "period": "Period",
}


class AlertKind(StrEnum):
    NEW_EVENT = "new_event"
    EVENT_CHANGED = "event_changed"
    EVENT_REMOVED = "event_removed"
    NEW_REGIONAL = "new_regional"
    REGIONAL_CHANGED = "regional_changed"
    REGIONAL_REMOVED = "regional_removed"
    REMINDER = "reminder"
    REGISTRATION_OPENING = "registration_opening"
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


def new_event(page: EventPage) -> Alert:
    return Alert(
        AlertKind.NEW_EVENT,
        f"NEW: {page.title} ({page.period})",
        _page_detail("NEW EVENT", page),
        page.url,
        page_url=page.url,
    )


def event_changed(page: EventPage, changes: tuple[FieldChange, ...]) -> Alert:
    detail = _page_detail("EVENT CHANGED", page) + "\n" + _changes_text(changes)
    return Alert(AlertKind.EVENT_CHANGED, f"CHANGED: {page.title}", detail, page.url, page_url=page.url)


def event_removed(page: EventPage) -> Alert:
    return Alert(
        AlertKind.EVENT_REMOVED,
        f"REMOVED: {page.title}",
        _page_detail("EVENT REMOVED", page),
        page.url,
        page_url=page.url,
    )


def new_regional(regional_id: int, r: Regional, tournament: str = REGIONAL) -> Alert:
    return _regional_alert(AlertKind.NEW_REGIONAL, f"NEW {tournament.upper()}", regional_id, r, tournament)


def regional_changed(
    regional_id: int, r: Regional, changes: tuple[FieldChange, ...], restored: bool, tournament: str = REGIONAL
) -> Alert:
    label = "BACK ON THE LIST" if restored else f"{tournament.upper()} CHANGED"
    alert = _regional_alert(AlertKind.REGIONAL_CHANGED, label, regional_id, r, tournament)
    if changes:
        alert = Alert(alert.kind, alert.headline, alert.detail + "\n" + _changes_text(changes), alert.link, regional_id)
    return alert


def regional_removed(regional_id: int, r: Regional, tournament: str = REGIONAL) -> Alert:
    return _regional_alert(AlertKind.REGIONAL_REMOVED, f"{tournament.upper()} REMOVED", regional_id, r, tournament)


def reminder(regional_id: int, r: Regional, days_left: int, tournament: str = REGIONAL) -> Alert:
    when = "TODAY" if days_left == 0 else f"in {days_left}d"
    return _regional_alert(AlertKind.REMINDER, f"SOON ({when})", regional_id, r, tournament)


def registration_opening(regional_id: int, r: Regional, opens_at: dt.datetime, tournament: str = REGIONAL) -> Alert:
    local = opens_at.astimezone()
    label = f"REGISTRATION OPENS {local:%d %b %H:%M}"
    return _regional_alert(AlertKind.REGISTRATION_OPENING, label, regional_id, r, tournament)


def summary(pages: list[EventPage], upcoming: list[tuple[Regional, str]]) -> Alert:
    """First-run message; ``upcoming`` pairs each tournament with its type."""
    lines = ["Bounty Board is set up. Upcoming tournaments in your regions:", ""]
    lines += [f"  {r.date_text:<24} {t:<18} {r.venue}  ({r.organizer})" for r, t in upcoming] or ["  (none listed yet)"]
    lines += ["", "Current event pages:"] + [f"  {p.title} - {p.period}" for p in pages]
    headline = f"Watching {len(pages)} events, {len(upcoming)} upcoming tournaments"
    return Alert(AlertKind.SUMMARY, headline, "\n".join(lines))


def site_warning(problem: str) -> Alert:
    return Alert(AlertKind.SITE_WARNING, "Site check problem", problem)


def test() -> Alert:
    return Alert(AlertKind.TEST, "Test notification: it works!", "Test notification from Bounty Board.")


def _regional_alert(kind: AlertKind, label: str, regional_id: int, r: Regional, tournament: str) -> Alert:
    detail = (
        f"{label} [{r.region}] {tournament} - {r.organizer}\n"
        f"  Date: {r.date_text}\n"
        f"  Venue: {r.venue}\n"
        + (f"  Note: {r.registration_note}\n" if r.registration_note else "")
        + f"  Registration: {r.link}\n"
        f"  Info: {r.page_url}"
    )
    return Alert(kind, f"{label}: {r.date_text} - {city_of(r.venue)}", detail, r.link, regional_id)


def _page_detail(label: str, page: EventPage) -> str:
    return f"{label}: {page.title}\n  Type: {page.kind}\n  Period: {page.period}\n  {page.url}"


def _changes_text(changes: tuple[FieldChange, ...]) -> str:
    return "\n".join(
        f"  {FIELD_LABELS.get(c.field, c.field)}: {c.old or '(empty)'} → {c.new or '(empty)'}" for c in changes
    )
