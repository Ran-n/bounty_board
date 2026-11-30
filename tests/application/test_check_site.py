#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:16.629256
Revised: 2026/11/15 00:18:13.500952
"""

import logging
import threading

import pytest

from bounty_board.application.ports.site import SiteLayoutError, SourceError
from bounty_board.domain.alerts import AlertKind
from tests.fakes import HOME, REG_URL, page, product, regional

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
    assert "1 upcoming tournament" in wired.notifier.sent[0].title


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


def test_new_page_alert_says_where_it_is(wired):
    first_run(wired)
    assert wired.source.located == []  # the summary needs no locations
    fest = "https://example.test/events/fest.html"
    wired.source.pages.append(page(fest, title="Fest", kind="Convention Event"))
    wired.source.locations[fest] = ["Messe Essen, Messeplatz 1, 45131 Essen, Germany"]
    wired.check.run()
    assert wired.source.located == [fest]  # only the new page is read
    [n] = wired.board.notifications()[:1]
    assert n.kind == "new_event" and n.title.endswith("Essen, Germany")
    assert "Messe Essen, Messeplatz 1, 45131 Essen, Germany" in n.body


def test_unreadable_location_still_alerts_the_new_page(wired, caplog):
    first_run(wired)
    fest = "https://example.test/events/fest.html"
    wired.source.pages.append(page(fest, title="Fest", kind="Convention Event"))
    wired.source.locations[fest] = SourceError("timeout")
    wired.check.run()
    [n] = wired.board.notifications()[:1]
    assert n.kind == "new_event" and len(n.body.splitlines()) == 5  # with a line saying the location is unknown
    assert "could not read the location" in caplog.text


def test_locations_are_not_read_when_new_event_alerts_are_off(wired, settings):
    first_run(wired)
    settings.update(lambda s: setattr(s.alerts, "new_events", False))
    wired.source.pages.append(page("https://example.test/events/fest.html", title="Fest"))
    wired.check.run()
    assert wired.source.located == []


def test_missed_venues_warn_once_per_page_and_fail_every_run(wired, caplog):
    first_run(wired)
    wired.source.missed[REG_URL] = 2
    report = wired.check.run()
    assert "2 venues on “Regionals A” couldn't be read." in report.outcome.error
    [n] = [n for n in wired.board.notifications() if n.kind == "site_warning"]
    assert n.link == REG_URL
    report = wired.check.run()
    assert "couldn't be read" in report.outcome.error  # still reported, and logged, every run...
    assert caplog.text.count("could not be parsed") == 2
    assert [n.kind for n in wired.board.notifications()].count("site_warning") == 1  # ...but alerted once


def test_missed_venues_are_alerted_on_the_first_run_too(wired):
    wired.source.missed[REG_URL] = 1
    first_run(wired)
    assert sorted(kinds(wired.board)) == ["site_warning", "summary"]


def test_page_listing_nothing_with_venues_named_is_a_problem(wired):
    first_run(wired, [])
    wired.source.missed[REG_URL] = 1
    assert "1 venue on “Regionals A” couldn't be read." in wired.check.run().outcome.error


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
    layout = "The One Piece site sent an answer the app doesn't understand; the site may have changed."
    assert not report.outcome.ok and report.outcome.error.startswith(layout)
    assert kinds(wired.board) == ["site_warning"] and wired.board.notifications()[0].body.startswith(layout)


def test_network_failure_fails_quietly(wired):
    wired.source.pages = SourceError("offline")
    report = wired.check.run()
    assert not report.outcome.ok and wired.board.notifications() == []
    assert (
        wired.board.last_run().outcome.error
        == "Couldn't reach the One Piece site. Check the internet connection and try again in a while."
    )


def test_failed_regionals_page_is_reported_but_others_continue(wired):
    first_run(wired)
    wired.source.regionals[REG_URL] = SourceError("timeout")
    report = wired.check.run()
    assert (
        report.outcome.ok
        and report.outcome.error
        == "Regionals A: Couldn't reach the One Piece site. Check the internet connection and try again in a while."
    )
    assert wired.board.regionals()[0].removed_at is None


def test_empty_regionals_page_never_wipes_known_events(wired):
    first_run(wired)
    wired.source.regionals[REG_URL] = []
    report = wired.check.run()
    assert "No tournaments could be read on “Regionals A”, which listed some before" in report.outcome.error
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


def test_changed_prizes_are_kept_in_the_history(wired, clock):
    from bounty_board.domain.prizes import PRIZES_FIELD, PrizeTier

    first_run(wired)
    assert wired.board.changes(wired.board.regionals()[0].id) == []  # first prizes are not a change
    clock.advance(hours=1)
    wired.source.prizes[REG_URL] = (PrizeTier("Champion", ("Trophy",)),)
    wired.check.run()
    [v] = wired.board.regionals()
    [(at, change)] = wired.board.changes(v.id)
    assert change.field == PRIZES_FIELD and change.new == "Champion: Trophy" and "Promotion Playmat" in change.old
    assert v.last_changed_at == at == clock()


def test_unchanged_or_missing_prizes_leave_no_history(wired):
    first_run(wired)
    wired.check.run()
    wired.source.prizes[REG_URL] = ()
    wired.check.run()
    assert wired.board.changes(wired.board.regionals()[0].id) == []


def _all_at_once(monkeypatch, *methods, parties=None):
    """Make each call of the ``(object, name)`` methods wait until ``parties`` calls (one per method by default)
    are in: a check making them one after another fails."""
    barrier = threading.Barrier(parties or len(methods))
    for owner, name in methods:
        original = getattr(owner, name)

        def waiting(*args, _original=original):
            barrier.wait(timeout=5)
            return _original(*args)

        monkeypatch.setattr(owner, name, waiting)


def test_store_events_products_and_the_event_list_are_read_at_once(wired, settings, monkeypatch):
    settings.update(lambda s: setattr(s, "home", HOME))
    _all_at_once(
        monkeypatch,
        (wired.store_source, "search"),
        (wired.product_source, "fetch_products"),
        (wired.source, "fetch_event_pages"),
    )
    report = first_run(wired)
    assert report.outcome.ok and wired.store_source.searches


def test_tournament_pages_are_read_side_by_side(wired, monkeypatch):
    first_run(wired)
    wired.source.regionals[OTHER] = [regional(organizer="Treasure", page_url=OTHER, link="https://reg.test/9")]
    _all_at_once(monkeypatch, (wired.source, "fetch_regionals"), parties=2)
    assert wired.check.run().outcome.regionals_found == 2


def test_unreadable_tournament_pages_are_reported_in_the_sites_order(wired, monkeypatch):
    first_run(wired)
    wired.source.regionals = {REG_URL: SourceError("timeout"), OTHER: SourceError("timeout")}
    original = wired.source.fetch_regionals
    first, other_done = wired.source.tournament_pages(wired.source.pages)[0], threading.Event()

    def first_page_slowest(url):
        if url == first:
            assert other_done.wait(5)  # ends last for certain, not just usually
        try:
            return original(url)
        finally:
            if url != first:
                other_done.set()

    monkeypatch.setattr(wired.source, "fetch_regionals", first_page_slowest)
    error = wired.check.run().outcome.error
    assert error.index("Regionals A") < error.index("Treasure Cup")


def test_new_pages_locations_are_read_side_by_side(wired, monkeypatch):
    first_run(wired)
    fests = [f"https://example.test/events/fest-{n}.html" for n in (1, 2)]
    for n, url in enumerate(fests):
        wired.source.pages.append(page(url, title=f"Fest {n}", kind="Convention Event"))
        wired.source.locations[url] = [f"Hall {n}, Essen, Germany"]
    _all_at_once(monkeypatch, (wired.source, "fetch_locations"), parties=2)
    wired.check.run()
    assert sorted(wired.source.located) == fests


BUG = "Something went wrong inside the app. The details are in the log."


@pytest.mark.regression
def test_a_bug_reading_the_products_still_finishes_the_check(wired, caplog):
    """Read side by side, one source's bug raised out of the check: the run was never finished (so the scheduler
    checked again every minute) and the alerts the other sources had already stored were never sent."""
    wired.product_source.result = RuntimeError("parser bug")
    report = first_run(wired)
    assert report.outcome.ok and report.outcome.error == f"Product list: {BUG}"
    assert wired.board.last_run().finished_at is not None
    assert "failure.products failed" in caplog.text and "RuntimeError: parser bug" in caplog.text


@pytest.mark.regression
def test_a_bug_reading_the_event_list_still_sends_the_products_alerts(wired, monkeypatch, caplog):
    first_run(wired)
    wired.product_source.result = [product()]
    wired.check.run()
    sent = len(wired.notifier.sent)
    wired.product_source.result = [product(), product(link="https://example.test/products/op19.html", title="OP-19")]
    monkeypatch.setattr(wired.source, "fetch_event_pages", lambda: (_ for _ in ()).throw(RuntimeError("bug")))
    report = wired.check.run()
    assert not report.outcome.ok and report.outcome.error == BUG
    assert wired.board.last_run().finished_at is not None
    assert len(wired.notifier.sent) == sent + 1 and "OP-19" in "\n".join(wired.notifier.sent[-1].headlines)
    assert "site check failed" in caplog.text


CHECK_LOGGER = "bounty_board.application.check_site"


@pytest.mark.regression
def test_a_crash_while_recording_still_ends_the_run_and_sends_what_was_found(wired, clock, caplog):
    """An unexpected error after the run began (a database error, a bug) escaped with the run never finished, so
    the scheduler (which saw no failed run) checked again every minute; and the page alerts whose changes were
    already stored were lost for good."""
    first_run(wired)
    clock.advance(hours=7)
    wired.source.pages.append(page("https://example.test/events/fest.html", title="Fest"))
    wired.source.tournament_pages = lambda pages: (_ for _ in ()).throw(RuntimeError("db gone"))
    with caplog.at_level(logging.ERROR, CHECK_LOGGER), pytest.raises(RuntimeError, match="db gone"):
        wired.check.run()
    run = wired.board.last_run()
    assert run.finished_at is not None and not run.outcome.ok and run.outcome.error == BUG
    assert "new_event" in kinds(wired.board)
    assert any(r.name == CHECK_LOGGER and r.levelno == logging.ERROR and r.exc_info for r in caplog.records)


def test_a_crash_on_the_first_run_sends_no_per_page_alerts(wired):
    wired.source.pages = [page()]
    wired.source.tournament_pages = lambda pages: (_ for _ in ()).throw(RuntimeError("db gone"))
    with pytest.raises(RuntimeError):
        wired.check.run()
    assert wired.board.last_run().finished_at is not None and kinds(wired.board) == []


def test_alerts_are_not_sent_twice_when_the_crash_comes_during_dispatch(wired, monkeypatch):
    first_run(wired)
    wired.source.pages.append(page("https://example.test/events/fest.html", title="Fest"))
    calls = []

    def broken(batch):
        calls.append(batch)
        raise RuntimeError("channel bug")

    monkeypatch.setattr(wired.dispatcher, "dispatch", broken)
    with pytest.raises(RuntimeError, match="channel bug"):
        wired.check.run()
    assert len(calls) == 1 and wired.board.last_run().finished_at is not None


def test_a_failure_while_ending_the_run_is_logged_and_the_first_error_raised(wired, monkeypatch, caplog):
    wired.source.pages = [page()]
    wired.source.tournament_pages = lambda pages: (_ for _ in ()).throw(RuntimeError("first"))

    def no_finish(*args):
        raise OSError("disk")

    monkeypatch.setattr(wired.check, "_finish", no_finish)
    with caplog.at_level(logging.ERROR, CHECK_LOGGER), pytest.raises(RuntimeError, match="first"):
        wired.check.run()
    assert "could not end site check run" in caplog.text


@pytest.mark.regression
def test_a_bug_on_one_tournament_page_is_that_pages_problem_only(wired, caplog):
    """``outcome.result()`` raised a non-source error out of the whole check; now only that page is reported."""
    first_run(wired)
    wired.source.regionals[OTHER] = [regional(organizer="Treasure", page_url=OTHER, link="https://reg.test/9")]
    wired.source.regionals[REG_URL] = RuntimeError("parser bug")
    with caplog.at_level(logging.ERROR, CHECK_LOGGER):
        report = wired.check.run()
    assert report.outcome.ok and report.outcome.error == f"Regionals A: {BUG}"
    assert report.outcome.regionals_found == 1  # the other page went on
    assert any(r.levelno == logging.ERROR and "failed" in r.getMessage() and r.exc_info for r in caplog.records)


def layout_runs(wired, clock, *problems):
    """Run the check once per entry (a layout error, or ``None`` for a healthy site) 20 minutes apart."""
    for problem in problems:
        wired.source.pages = SiteLayoutError("no cards") if problem else [page()]
        wired.check.run()
        clock.advance(minutes=20)


@pytest.mark.regression
def test_a_broken_layout_warns_once_per_outage(wired, clock):
    """The site warning was sent again at every retry (every 15 minutes) for as long as the layout stayed broken."""
    layout_runs(wired, clock, True, True, True)
    assert kinds(wired.board).count("site_warning") == 1


def test_a_broken_layout_warns_again_after_the_site_recovered(wired, clock):
    layout_runs(wired, clock, True, False, True)
    assert kinds(wired.board).count("site_warning") == 2


def test_a_broken_layout_warns_again_when_the_previous_failure_was_another(wired, clock):
    wired.source.pages = SourceError("offline")
    wired.check.run()
    clock.advance(minutes=20)
    layout_runs(wired, clock, True)
    assert kinds(wired.board).count("site_warning") == 1


def test_a_repeated_layout_warning_is_logged_not_sent(wired, clock, caplog):
    layout_runs(wired, clock, True)
    with caplog.at_level(logging.INFO, CHECK_LOGGER):
        layout_runs(wired, clock, True)
    assert "already sent for this outage" in caplog.text


@pytest.mark.regression
def test_locations_are_read_only_for_pages_the_keywords_let_through(wired, settings):
    """The venues of every new page were fetched, including those of pages whose alert the keywords drop."""
    first_run(wired)
    settings.update(lambda s: setattr(s, "event_keywords", ["fest"]))
    fest = "https://example.test/events/fest.html"
    wired.source.pages += [page(fest, title="Fest"), page("https://example.test/events/cup.html", title="Some Cup")]
    wired.source.locations[fest] = ["Hall, Essen, Germany"]
    wired.check.run()
    assert wired.source.located == [fest]


@pytest.mark.regression
def test_a_page_that_never_had_prizes_does_not_warn_every_check(wired, caplog):
    """ "no prize table parsed" was a WARNING at every check, for pages that never have a table."""
    wired.source.prizes[REG_URL] = ()
    first_run(wired)
    with caplog.at_level(logging.DEBUG, CHECK_LOGGER):
        wired.check.run()
    assert "no prize table" in caplog.text
    assert not [r for r in caplog.records if "no prize table" in r.getMessage() and r.levelno >= logging.INFO]


def test_a_page_that_lost_its_prize_table_warns(wired, caplog):
    first_run(wired)
    wired.source.prizes[REG_URL] = ()
    with caplog.at_level(logging.WARNING, CHECK_LOGGER):
        wired.check.run()
    assert [r for r in caplog.records if "no prize table" in r.getMessage() and r.levelno == logging.WARNING]


@pytest.mark.regression
def test_alerts_that_cannot_be_sent_after_a_crash_are_logged_and_the_run_still_ends(wired, clock, monkeypatch, caplog):
    first_run(wired)
    clock.advance(hours=7)
    wired.source.pages.append(page("https://example.test/events/fest.html", title="Fest"))
    wired.source.tournament_pages = lambda pages: (_ for _ in ()).throw(RuntimeError("db gone"))

    def broken(batch):
        raise OSError("channel down")

    monkeypatch.setattr(wired.dispatcher, "dispatch", broken)
    with caplog.at_level(logging.ERROR, CHECK_LOGGER), pytest.raises(RuntimeError, match="db gone"):
        wired.check.run()
    run = wired.board.last_run()
    assert run.finished_at is not None and not run.outcome.ok and run.outcome.error == BUG
    [record] = [r for r in caplog.records if "could not send the alerts found before" in r.getMessage()]
    assert record.name == CHECK_LOGGER and record.levelno == logging.ERROR and record.exc_info


@pytest.mark.regression
def test_a_bug_reading_one_new_pages_location_still_alerts_every_new_page(wired, caplog):
    """Anything but a ``SourceError`` ended the check after the new pages were stored: their alerts were never
    sent, and the next check no longer saw them as new."""
    first_run(wired)
    fest, cup = "https://example.test/events/fest.html", "https://example.test/events/cup.html"
    wired.source.pages += [page(fest, title="Fest", kind="Convention Event"), page(cup, title="Cup", kind="Cup")]
    wired.source.locations[fest] = TypeError("a page layout the parser didn't expect")
    wired.source.locations[cup] = ["Messe Essen, Germany"]
    with caplog.at_level(logging.ERROR):
        report = wired.check.run()
    assert report.outcome.ok
    new = [n for n in wired.board.notifications() if n.kind == "new_event"]
    assert len(new) == 2, "the page whose location failed is announced too"
    assert f"reading the location of {fest} failed" in caplog.text
