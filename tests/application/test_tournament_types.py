#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:04.159069
Revised: 2026/10/05 11:15:04.159069

Treasure Cups and Extra Grand Battles next to Regionals: typed from their
page title, filtered on the board, and alerting only when their type is on.
"""

from bounty_board.application.board_filters import RegionalFilter, filter_regionals
from bounty_board.domain.alerts import AlertKind
from tests.fakes import PICTURES, REG_URL, page, regional

CUP_URL = "https://example.test/events/treasure-cup-dec-2026.html"


def run(wired, regionals=None, cups=None):
    wired.source.pages = [page(), page(CUP_URL, title="Treasure Cup December 2026")]
    wired.source.regionals = {REG_URL: regionals or [regional()], CUP_URL: cups or []}
    return wired.check.run()


def cup(organizer="Shop", date_text="December 12, 2026", venue="Shop, Porto, Portugal"):
    return regional(organizer=organizer, date_text=date_text, venue=venue, page_url=CUP_URL)


def kinds(wired):
    return [n.kind for n in wired.board.notifications()]


def test_board_types_each_tournament_from_its_page(wired):
    run(wired, cups=[cup()])
    views = {v.regional.organizer: v for v in wired.board.regionals()}
    assert views["Victory Road"].tournament == "Regional" and views["Shop"].tournament == "Treasure Cup"
    assert wired.board.tournament_types(list(views.values())) == ["Regional", "Treasure Cup"]
    assert views["Shop"].prize_pictures == PICTURES


def test_filter_by_type_and_search_by_type(wired):
    run(wired, cups=[cup()])
    views, today = wired.board.regionals(), wired.board.today()
    only_cups = filter_regionals(views, RegionalFilter(types=frozenset({"Treasure Cup"})), today)
    assert [v.regional.organizer for v in only_cups] == ["Shop"]
    assert [v.regional.organizer for v in filter_regionals(views, RegionalFilter(query="treasure"), today)] == ["Shop"]
    assert len(filter_regionals(views, RegionalFilter(), today)) == 2


def test_new_treasure_cup_is_quiet_until_its_type_is_switched_on(wired, settings):
    run(wired)
    run(wired, cups=[cup()])
    assert AlertKind.NEW_REGIONAL.value not in kinds(wired)

    settings.update(lambda s: s.alerts.tournament_types.append("Treasure Cup"))
    run(wired, cups=[cup(), cup(organizer="Other shop", venue="Shop, Vigo, Spain")])
    [message] = wired.notifier.sent[-1:]
    assert "NEW TREASURE CUP" in message.body and "Other shop" in message.body


def test_reminders_follow_the_type_setting(wired, settings):
    run(wired, cups=[cup(date_text="October 10, 2026")])
    assert "reminder" not in kinds(wired)  # first run logs due reminders; the cup's type is off
    settings.update(lambda s: s.alerts.tournament_types.append("Treasure Cup"))
    [due] = wired.timed.due()
    assert due.kind is AlertKind.REMINDER and "Treasure Cup - Shop" in due.detail


def test_first_run_summary_lists_only_types_that_alert(wired):
    run(wired, cups=[cup()])
    summary = wired.notifier.sent[0].body
    assert "Victory Road" in summary and "Shop" not in summary.split("Current event pages")[0]
