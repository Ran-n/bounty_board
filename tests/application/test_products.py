#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 14:51:28.334711
Revised: 2026/11/02 08:41:08.221552

The product list use case: quiet first read, alerts for new and changed
products, the NEW flag, and its place in the site check.
"""

import datetime as dt
from dataclasses import replace

import pytest

from bounty_board.application.ports.site import SiteLayoutError, SourceError
from bounty_board.domain.alerts import AlertKind
from bounty_board.domain.products import RELEASE_GRACE_DAYS, ProductDetails
from tests.fakes import REG_URL, page, product, regional

EB05 = product(link="https://example.test/products/eb05.html", title="EXTRA BOOSTER [EB-05]", release_date=None)


def kinds(board) -> list[str]:
    return [n.kind for n in board.notifications()]


def test_first_read_stores_everything_without_alerts(wired):
    wired.product_source.result = [product(), EB05]
    update = wired.products.update()
    assert update.alerts == [] and update.found == 2 and update.problem == ""
    assert [v.product.title for v in wired.products.listing()] == [product().title, EB05.title]


def test_announced_products_alert_and_show_as_new(wired, clock):
    wired.product_source.result = [product()]
    wired.products.update()
    clock.advance(hours=6)
    wired.product_source.result = [product(), EB05]
    update = wired.products.update()
    assert [a.kind for a in update.alerts] == [AlertKind.NEW_PRODUCT]
    assert update.alerts[0].link == EB05.link and EB05.title in update.alerts[0].headline
    views = {v.product.title: v for v in wired.products.listing()}
    assert not views[product().title].is_new(clock.now)
    assert views[EB05.title].is_new(clock.now)
    clock.advance(days=8)
    assert not views[EB05.title].is_new(clock.now)


def test_changed_release_date_alerts_and_shows_as_changed(wired, clock):
    wired.product_source.result = [product()]
    wired.products.update()
    clock.advance(hours=6)
    wired.product_source.result = [replace(product(), release_date=dt.date(2026, 12, 4))]
    (alert,) = wired.products.update().alerts
    assert alert.kind == AlertKind.PRODUCT_CHANGED
    assert "Release date: 20 Nov 2026 → 04 Dec 2026" in alert.detail
    (view,) = wired.products.listing()
    assert view.is_changed(clock.now) and view.last_changed_at == clock.now
    assert [c.field for _, c in wired.products.changes(view.id)] == ["release_date"]


def test_unchanged_list_is_quiet(wired):
    wired.product_source.result = [product()]
    wired.products.update()
    assert wired.products.update().alerts == []


def test_alert_switches_are_followed(wired, settings):
    wired.product_source.result = [product()]
    wired.products.update()

    def quiet(s):
        s.alerts.new_products = False
        s.alerts.changes = False

    settings.update(quiet)
    wired.product_source.result = [replace(product(), price="USD $5.49 per pack"), EB05]
    update = wired.products.update()
    assert update.alerts == [] and update.found == 2
    assert len(wired.products.listing()) == 2  # still stored and listed


def test_unreadable_list_is_a_problem_not_a_crash(wired):
    wired.product_source.result = SourceError("products down")
    update = wired.products.update()
    assert (
        update.alerts == []
        and update.problem
        == "Product list: Couldn't reach the One Piece site. Check the internet connection and try again in a while."
    )
    assert wired.products.listing() == []


def test_empty_listing_has_nothing_new(wired):
    assert wired.products.listing() == []


# ------------------------------------------------------------------ in the site check


def checked_once(w):
    w.source.pages = [page()]
    w.source.regionals = {REG_URL: [regional()]}
    w.product_source.result = [product()]
    w.check.run()


def test_check_reads_products_and_sends_their_alerts_with_the_rest(wired, clock):
    checked_once(wired)
    assert wired.product_source.reads == 1
    assert AlertKind.NEW_PRODUCT.value not in kinds(wired.board)  # first read: quiet
    clock.advance(hours=7)
    wired.product_source.result = [product(), EB05]
    report = wired.check.run()
    assert report.outcome.ok and report.outcome.alerts == 1
    assert kinds(wired.board)[0] == AlertKind.NEW_PRODUCT.value


def test_product_alerts_go_out_when_the_event_list_is_down(wired, clock):
    checked_once(wired)
    clock.advance(hours=7)
    wired.source.pages = SourceError("site down")
    wired.product_source.result = [product(), EB05]
    report = wired.check.run()
    assert not report.outcome.ok
    assert kinds(wired.board)[0] == AlertKind.NEW_PRODUCT.value


def test_product_alerts_go_out_with_a_layout_warning(wired, clock):
    checked_once(wired)
    clock.advance(hours=7)
    wired.source.pages = SiteLayoutError("no cards")
    wired.product_source.result = [product(), EB05]
    wired.check.run()
    assert set(kinds(wired.board)[:2]) == {AlertKind.NEW_PRODUCT.value, AlertKind.SITE_WARNING.value}


def test_unreadable_products_are_reported_in_the_check(wired, clock):
    checked_once(wired)
    clock.advance(hours=7)
    wired.product_source.result = SourceError("products down")
    report = wired.check.run()
    assert (
        report.outcome.ok
        and "Product list: Couldn't reach the One Piece site. Check the internet connection and try again in a while."
        in report.outcome.error
    )


def test_an_old_product_turning_up_late_is_stored_quietly(wired, clock):
    wired.product_source.result = [product()]
    wired.products.update()
    clock.advance(hours=6)
    late = product(link="https://example.test/products/st12.php", title="[ST-12]", release_date=dt.date(2024, 3, 15))
    put_up_long_ago = replace(EB05, listed_on=dt.date(2026, 8, 20))
    wired.product_source.result = [product(), late, put_up_long_ago]
    update = wired.products.update()
    assert update.alerts == [] and update.found == 3
    assert not any(v.is_new(clock.now) for v in wired.products.listing())


def test_a_product_put_up_since_the_last_read_is_news_even_if_already_out(wired, clock):
    wired.product_source.result = [product()]
    wired.products.update()
    clock.advance(days=3)
    surprise = product(
        link="https://example.test/products/dp12.html",
        title="Double Pack Set Vol.12",
        release_date=dt.date(2026, 10, 1),
        listed_on=dt.date(2026, 10, 6),
    )
    wired.product_source.result = [product(), surprise]
    (alert,) = wired.products.update().alerts
    assert alert.kind == AlertKind.NEW_PRODUCT and surprise.title in alert.headline


# ------------------------------------------------------------------ product pages


def test_a_product_page_is_read_once_per_session(wired):
    wired.product_source.details[EB05.link] = ProductDetails(facts=(("MSRP", "USD $4.99"),))
    assert wired.products.known_details(EB05.link) is None
    assert wired.products.details(EB05.link).facts == (("MSRP", "USD $4.99"),)
    assert wired.products.details(EB05.link) == wired.products.known_details(EB05.link)
    assert wired.product_source.pages_read == [EB05.link]


def test_a_product_page_that_fails_is_tried_again(wired):
    wired.product_source.details[EB05.link] = SourceError("page down")
    with pytest.raises(SourceError):
        wired.products.details(EB05.link)
    assert wired.products.known_details(EB05.link) is None
    wired.product_source.details[EB05.link] = ProductDetails(lead=("Back up",))
    assert wired.products.details(EB05.link).lead == ("Back up",)
    assert wired.product_source.pages_read == [EB05.link, EB05.link]


# ------------------------------------------------------------------ release reminders and release day

TOMORROW = dt.date(2026, 10, 5)
"""The day after the test clock's start."""


def stored_quietly(w, *products):
    w.product_source.result = list(products)
    w.products.update()


def test_reminder_before_release_then_alert_on_the_day_each_sent_once(wired, clock):
    stored_quietly(wired, product(release_date=TOMORROW))
    (soon,) = wired.products.due()
    assert soon.kind is AlertKind.PRODUCT_RELEASE_SOON and soon.headline.startswith("SOON (TOMORROW): ")
    assert soon.product_id is not None and soon.link == product().link
    wired.dispatcher.dispatch([soon])
    assert wired.products.due() == []
    clock.advance(days=1)
    (out,) = wired.products.due()
    assert out.kind is AlertKind.PRODUCT_RELEASED and out.headline.startswith("OUT TODAY: ")
    wired.dispatcher.dispatch([out])
    assert wired.products.due() == []
    clock.advance(days=1)
    assert wired.products.due() == []


def test_a_new_release_date_gets_its_own_reminder(wired, settings, clock):
    settings.update(lambda s: setattr(s, "release_remind_days_before", 3))
    stored_quietly(wired, product(release_date=TOMORROW))
    wired.dispatcher.dispatch(wired.products.due())
    clock.advance(minutes=5)
    stored_quietly(wired, product(release_date=dt.date(2026, 10, 7)))
    (soon,) = wired.products.due()
    assert soon.kind is AlertKind.PRODUCT_RELEASE_SOON and "in 3d" in soon.headline


def test_no_reminder_too_early_and_only_the_day_when_set_to_zero(wired, settings, clock):
    stored_quietly(wired, product(release_date=dt.date(2026, 10, 6)))
    assert wired.products.due() == []  # 2 days ahead, default reminder 1 day before
    settings.update(lambda s: setattr(s, "release_remind_days_before", 0))
    clock.advance(days=1)
    assert wired.products.due() == []
    clock.advance(days=1)
    assert [a.kind for a in wired.products.due()] == [AlertKind.PRODUCT_RELEASED]


def test_no_release_alerts_when_turned_off_undated_or_already_out(wired, settings):
    stored_quietly(
        wired,
        product(release_date=TOMORROW),
        product(link="https://example.test/products/old.html", title="Old", release_date=dt.date(2026, 9, 1)),
        EB05,
    )
    assert len(wired.products.due()) == 1
    settings.update(lambda s: setattr(s.alerts, "product_releases", False))
    assert wired.products.due() == []


def test_timed_alerts_include_product_releases(wired):
    stored_quietly(wired, product(release_date=TOMORROW))
    assert [a.kind for a in wired.timed.due()] == [AlertKind.PRODUCT_RELEASE_SOON]


@pytest.mark.regression
def test_a_release_day_missed_because_the_pc_was_off_is_announced_late(wired, clock):
    """The release day alert only fired when the app ran on that very calendar day, so a PC that was off that day
    never got it."""
    stored_quietly(wired, product(release_date=TOMORROW))
    clock.advance(days=2)  # release was yesterday
    (out,) = wired.products.due()
    assert out.kind is AlertKind.PRODUCT_RELEASED


def test_a_late_release_day_alert_is_sent_once(wired, clock):
    stored_quietly(wired, product(release_date=TOMORROW))
    clock.advance(days=2)
    wired.dispatcher.dispatch(wired.products.due())
    clock.advance(days=1)
    assert wired.products.due() == []


def test_a_release_day_alert_sent_on_the_day_is_not_sent_again_after(wired, clock):
    stored_quietly(wired, product(release_date=TOMORROW))
    clock.advance(days=1)
    wired.dispatcher.dispatch(wired.products.due())
    clock.advance(days=2)
    assert wired.products.due() == []


def test_the_release_day_catch_up_ends_after_its_grace(wired, clock):
    stored_quietly(wired, product(release_date=TOMORROW))
    clock.advance(days=1 + RELEASE_GRACE_DAYS + 1)
    assert wired.products.due() == []


def test_a_product_first_listed_after_its_release_is_not_announced(wired, clock):
    clock.advance(days=2)
    stored_quietly(wired, product(release_date=TOMORROW))
    assert wired.products.due() == []


def test_a_moved_release_date_gets_a_new_catch_up(wired, clock):
    stored_quietly(wired, product(release_date=TOMORROW))
    clock.advance(days=1)
    wired.dispatcher.dispatch(wired.products.due())
    clock.advance(hours=1)
    stored_quietly(wired, product(release_date=dt.date(2026, 10, 4)))
    assert [a.kind for a in wired.products.due()] == [AlertKind.PRODUCT_RELEASED]
