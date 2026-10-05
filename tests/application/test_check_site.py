#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:16.629256
Revised: 2026/10/05 11:14:45.095019
"""

from bounty_board.application.ports.site import SiteLayoutError, SourceError
from bounty_board.domain.alerts import AlertKind
from tests.fakes import REG_URL, page, regional

OTHER = "https://example.test/events/treasure-cup.html"


def kinds(board) -> list[str]:
    return [n.kind for n in board.notifications()]


def first_run(w, regionals=None):
    w.source.pages = [page(), page(OTHER, title="Treasure Cup")]
    w.source.regionals = {REG_URL: regionals if regionals is not None else [regional()]}
    return w.check.run()


def test_first_run_sends_one_summary(wired):
    report = first_run(wired)
    assert report.first_run and report.outcome.ok
    assert report.outcome.pages_found == 2 and report.outcome.regionals_found == 1
    assert len(wired.notifier.sent) == 1
    assert kinds(wired.board) == [AlertKind.SUMMARY.value]
    assert "1 upcoming tournaments" in wired.notifier.sent[0].title


def test_second_run_without_changes_is_quiet(wired):
    first_run(wired)
    report = wired.check.run()
    assert not report.first_run and report.outcome.alerts == 0 and len(wired.notifier.sent) == 1


def test_new_page_and_new_regional_are_batched_in_one_message(wired, settings):
    first_run(wired)
    wired.source.pages.append(page("https://example.test/events/fest.html", title="Fest London"))
    wired.source.regionals[REG_URL].append(regional(organizer="PECO", venue="Rungis, France"))
    wired.check.run()
    message = wired.notifier.sent[-1]
    assert message.title == "Bounty Board: 2 event updates"
    assert sorted(kinds(wired.board)[:2]) == ["new_event", "new_regional"]


def test_changes_and_removals(wired, clock):
    first_run(wired, [regional(), regional(organizer="NoHEROES", venue="Munich, Germany")])
    clock.advance(hours=7)
    wired.source.pages = [page()]  # treasure cup page gone
    wired.source.regionals[REG_URL] = [regional(date_text="December 5-6, 2026")]
    wired.check.run()
    assert sorted(kinds(wired.board)[:3]) == ["event_removed", "regional_changed", "regional_removed"]


def test_regions_and_keywords_filter_alerts(wired, settings):
    first_run(wired)
    settings.update(lambda s: setattr(s, "event_keywords", ["fest"]))
    wired.source.pages.append(page("https://example.test/events/cup.html", title="Some Cup"))
    wired.source.regionals[REG_URL].append(regional(organizer="TAK", region="Oceania", venue="Sydney"))
    report = wired.check.run()
    assert report.outcome.alerts == 0


def test_alert_toggles_are_respected(wired, settings):
    first_run(wired)
    settings.update(lambda s: setattr(s.alerts, "new_regionals", False))
    wired.source.regionals[REG_URL].append(regional(organizer="PECO", venue="Rungis, France"))
    assert wired.check.run().outcome.alerts == 0


def test_site_layout_change_alerts_and_fails_run(wired):
    wired.source.pages = SiteLayoutError("no cards")
    report = wired.check.run()
    assert not report.outcome.ok and report.outcome.error == "no cards"
    assert kinds(wired.board) == ["site_warning"]


def test_network_failure_fails_quietly(wired):
    wired.source.pages = SourceError("offline")
    report = wired.check.run()
    assert not report.outcome.ok and wired.board.notifications() == []
    assert wired.board.last_run().outcome.error == "offline"


def test_failed_regionals_page_is_reported_but_others_continue(wired):
    first_run(wired)
    wired.source.regionals[REG_URL] = SourceError("timeout")
    report = wired.check.run()
    assert report.outcome.ok and "timeout" in report.outcome.error
    assert wired.board.regionals()[0].removed_at is None


def test_empty_regionals_page_never_wipes_known_events(wired):
    first_run(wired)
    wired.source.regionals[REG_URL] = []
    report = wired.check.run()
    assert "no regionals parsed" in report.outcome.error
    assert wired.board.regionals()[0].removed_at is None


def test_page_that_never_listed_regionals_is_not_a_problem(wired):
    first_run(wired, [])
    assert wired.check.run().outcome.error == ""


def test_prizes_are_stored_per_regionals_page(wired):
    first_run(wired)
    [v] = wired.board.regionals()
    assert v.prizes[-1].label == "Champion"


def test_a_page_without_prizes_keeps_the_stored_ones(wired):
    first_run(wired)
    wired.source.prizes[REG_URL] = ()
    report = wired.check.run()
    [v] = wired.board.regionals()
    assert report.outcome.ok and v.prizes[-1].label == "Champion"


def test_new_prize_table_replaces_the_old_one(wired):
    from bounty_board.domain.prizes import PrizeTier

    first_run(wired)
    wired.source.prizes[REG_URL] = (PrizeTier("Top 4", ("Promo",)),)
    wired.check.run()
    [v] = wired.board.regionals()
    assert v.prizes == (PrizeTier("Top 4", ("Promo",)),)
