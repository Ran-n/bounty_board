#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:16.995622
Revised: 2026/11/02 08:41:08.656402
"""

import datetime as dt

from bounty_board.application.players import Players
from bounty_board.domain.diff import diff_regionals
from tests.fakes import REG_URL, page, regional


def seed(wired, *regionals):
    wired.source.pages = [page()]
    wired.source.regionals = {REG_URL: list(regionals)}
    wired.check.run()  # first run: summary only


def test_reminder_inside_window_sent_once(wired, clock):
    # START is 2026-10-04; an event on 2026-10-10 is 6 days away (default window 14).
    seed(wired)
    wired.source.regionals[REG_URL] = [regional(date_text="October 10-11, 2026")]
    wired.check.run()
    reminders = [n for n in wired.board.notifications() if n.kind == "reminder"]
    assert len(reminders) == 1 and "in 6d" in reminders[0].title
    assert wired.timed.due() == []


def test_first_run_logs_due_reminders_without_sending(wired):
    seed(wired, regional(date_text="October 10-11, 2026"))
    assert len(wired.notifier.sent) == 1  # only the summary
    assert [n.kind for n in wired.board.notifications()].count("reminder") == 1
    assert wired.timed.due() == []


def test_reminder_outside_window_or_unfollowed_region(wired, settings):
    seed(
        wired,
        regional(date_text="December 5-6, 2026"),
        regional(organizer="TAK", region="Oceania", date_text="October 8, 2026"),
    )
    assert wired.timed.due() == []
    settings.update(lambda s: setattr(s, "remind_days_before", 90))
    assert len(wired.timed.due()) == 1


def test_date_change_rearms_reminder(wired, clock, uow):
    seed(wired, regional(date_text="October 10-11, 2026"))
    clock.advance(hours=1)
    moved = regional(date_text="October 12-13, 2026")
    with uow() as u:
        u.events.apply_regional_diff(diff_regionals(u.events.stored_regionals(REG_URL), [moved]), clock())
    clock.advance(hours=1)
    [alert] = wired.timed.due()
    assert alert.kind.value == "reminder" and "in 8d" in alert.headline


def test_registration_opening_window(wired, clock, settings):
    note = "Registration begins 5th October 9AM(CEST)"  # 2026-10-05 07:00 UTC
    seed(wired, regional(date_text="November 28-29, 2026", note=note))
    assert wired.timed.due() == []
    clock.now = dt.datetime(2026, 10, 5, 6, 40, tzinfo=dt.UTC)  # within the 30 min lead
    [alert] = wired.timed.due()
    assert alert.kind.value == "registration_opening"
    wired.dispatcher.dispatch([alert])
    assert wired.timed.due() == []


def test_registration_opening_too_late_is_skipped(wired, clock):
    seed(wired, regional(note="Registration begins 5th October 9AM(CEST)"))
    clock.now = dt.datetime(2026, 10, 6, 8, tzinfo=dt.UTC)  # > 12 h after opening
    assert wired.timed.due() == []


def test_entered_only_reminds_just_the_tournaments_a_player_is_going_to(wired, settings, uow, clock):
    seed(wired)
    settings.update(lambda s: setattr(s.alerts, "reminders_entered_only", True))
    wired.source.regionals[REG_URL] = [
        regional(date_text="October 10-11, 2026"),
        regional(organizer="B", date_text="October 9, 2026"),
    ]
    wired.check.run()
    assert wired.timed.due() == []  # nobody going: no reminders sent or due
    going = next(v.id for v in wired.board.regionals() if v.regional.organizer == "B")
    players = Players(uow, clock)
    players.set_going(going, players.add().id, True)
    [alert] = wired.timed.due()
    assert alert.kind.value == "reminder" and alert.regional_id == going


def test_disabled_toggles(wired, settings):
    seed(wired, regional(date_text="October 10-11, 2026"))
    settings.update(lambda s: setattr(s.alerts, "reminders", False))
    wired.source.regionals[REG_URL] = [regional(date_text="October 9-10, 2026")]
    wired.check.run()
    assert [n.kind for n in wired.board.notifications()].count("reminder") == 1  # only the first-run one


def test_sent_since_change_asks_the_log_since_the_field_last_changed():
    from bounty_board.application.timed_alerts import sent_since_change
    from bounty_board.domain.alerts import AlertKind

    changed, asked = dt.datetime(2026, 10, 1, tzinfo=dt.UTC), []

    def was_sent(kind, owner, since):
        asked.append((kind, owner, since))
        return True

    assert sent_since_change(was_sent, lambda owner, field: changed, AlertKind.REMINDER, 4, "date_text")
    assert asked == [("reminder", 4, changed)]


def test_opening_pending_asks_the_log_only_for_an_opening_that_is_due():
    from bounty_board.application.timed_alerts import opening_pending

    now, lead = dt.datetime(2026, 10, 4, 10, tzinfo=dt.UTC), dt.timedelta(minutes=30)
    asked = []

    def never_sent():
        asked.append(1)
        return False

    assert not opening_pending(None, lead, now, never_sent)
    assert not opening_pending(now + dt.timedelta(hours=2), lead, now, never_sent)
    assert not opening_pending(now - dt.timedelta(days=2), lead, now, never_sent)
    assert asked == []
    assert opening_pending(now + dt.timedelta(minutes=10), lead, now, never_sent) and asked == [1]
    assert not opening_pending(now, lead, now, lambda: True)
