#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.969912
Revised: 2026/10/04 16:56:04.851374

SQLite repositories against a real migrated database.
"""

import datetime as dt

import pytest
from sqlalchemy import inspect

from bounty_board.application.ports.store import Delivery, NewNotification, RunOutcome
from bounty_board.domain.diff import diff_pages, diff_regionals
from bounty_board.domain.geo import Coordinates
from tests.fakes import page, regional

T0 = dt.datetime(2026, 10, 1, 12, tzinfo=dt.UTC)
T1 = T0 + dt.timedelta(days=1)


def seed(uow, regionals):
    p = page()
    with uow() as u:
        u.events.apply_page_diff(diff_pages({}, {p.url: p}), T0)
        ids = u.events.apply_regional_diff(diff_regionals([], regionals), T0)
    return ids


def test_schema_has_every_table(engine):
    assert set(inspect(engine).get_table_names()) >= {
        "event_page",
        "event_page_change",
        "regional",
        "regional_change",
        "notification",
        "delivery",
        "check_run",
        "venue_location",
        "alembic_version",
    }


def test_pages_round_trip_with_changes_and_removal(uow):
    a, b = page("u/a"), page("u/b")
    with uow() as u:
        assert u.events.is_empty()
        u.events.apply_page_diff(diff_pages({}, {a.url: a, b.url: b}), T0)
    renamed = page("u/a", title="Renamed")
    with uow() as u:
        u.events.apply_page_diff(diff_pages(u.events.stored_pages(), {renamed.url: renamed}), T1)
    with uow() as u:
        tracked = {t.page.url: t for t in u.events.pages()}
        stored = u.events.stored_pages()
    assert tracked["u/a"].page.title == "Renamed" and tracked["u/a"].last_changed_at == T1
    assert tracked["u/b"].removed_at == T1 and stored["u/b"].removed
    assert tracked["u/a"].first_seen == T0


def test_regionals_ids_changes_and_last_change(uow):
    [rid] = seed(uow, [regional()])
    moved = regional(date_text="December 5-6, 2026")
    with uow() as u:
        d = diff_regionals(u.events.stored_regionals(moved.page_url), [moved])
        assert u.events.apply_regional_diff(d, T1) == []
    with uow() as u:
        [tracked] = u.events.regionals()
        history = u.events.changes(rid)
        assert u.events.last_change(rid, "date_text") == T1
        assert u.events.last_change(rid, "venue") is None
    assert tracked.regional.date_text == "December 5-6, 2026" and tracked.last_changed_at == T1
    assert [(at, c.field, c.old, c.new) for at, c in history] == [
        (T1, "date_text", "November 28-29, 2026", "December 5-6, 2026")
    ]


def test_regional_removed_then_restored(uow):
    r = regional()
    [rid] = seed(uow, [r])
    with uow() as u:
        u.events.apply_regional_diff(diff_regionals(u.events.stored_regionals(r.page_url), []), T1)
    with uow() as u:
        assert u.events.stored_regionals(r.page_url)[0].removed
        u.events.apply_regional_diff(diff_regionals(u.events.stored_regionals(r.page_url), [r]), T1)
    with uow() as u:
        assert u.events.regionals()[0].removed_at is None


def test_unit_of_work_rolls_back_on_error(uow):
    p = page()
    with pytest.raises(RuntimeError), uow() as u:
        u.events.apply_page_diff(diff_pages({}, {p.url: p}), T0)
        raise RuntimeError("boom")
    with uow() as u:
        assert u.events.is_empty()


def test_notifications_deliveries_and_read_state(uow):
    [rid] = seed(uow, [regional()])
    with uow() as u:
        first = u.notifications.add(NewNotification("reminder", "SOON", "body", "https://l", regional_id=rid), T0)
        second = u.notifications.add(NewNotification("summary", "Hi", "body"), T1)
        u.notifications.add_delivery(first, Delivery("toast", True, ""), T0)
        u.notifications.add_delivery(first, Delivery("email", False, "smtp down"), T0)
        u.notifications.add_delivery(first, Delivery("email", True, ""), T1)  # retry replaces
    with uow() as u:
        recent = u.notifications.recent(10)
        assert [n.id for n in recent] == [second, first]
        assert recent[1].deliveries == (Delivery("email", True, ""), Delivery("toast", True, ""))
        assert u.notifications.unread_count() == 2
        assert u.notifications.sent_since("reminder", rid, None)
        assert u.notifications.sent_since("reminder", rid, T0)
        assert not u.notifications.sent_since("reminder", rid, T1)
        assert not u.notifications.sent_since("registration_opening", rid, None)
        assert u.notifications.mark_all_read(T1) == 2
        assert u.notifications.unread_count() == 0


def test_runs(uow):
    with uow() as u:
        assert u.runs.last() is None
        failed = u.runs.start(T0)
        u.runs.finish(failed, RunOutcome(ok=False, error="down"), T0)
        good = u.runs.start(T1)
        u.runs.finish(good, RunOutcome(True, 21, 37, 2), T1)
        unfinished = u.runs.start(T1 + dt.timedelta(hours=1))
    with uow() as u:
        assert u.runs.last().id == good
        assert u.runs.last_successful().outcome == RunOutcome(True, 21, 37, 2, "")
        assert unfinished not in (u.runs.last().id,)


def test_venue_cache(uow):
    with uow() as u:
        u.venues.put("IFA, Elx, Spain", Coordinates(38.2, -0.6), T0)
        u.venues.put("Nowhere", None, T0)
    with uow() as u:
        assert u.venues.known() == {"IFA, Elx, Spain": Coordinates(38.2, -0.6), "Nowhere": None}
        u.venues.put("Nowhere", Coordinates(1, 2), T1)
    with uow() as u:
        assert u.venues.known()["Nowhere"] == Coordinates(1, 2)


def test_naive_datetimes_are_rejected(uow):
    with pytest.raises(Exception, match="naive"), uow() as u:
        u.runs.start(dt.datetime(2026, 1, 1))
