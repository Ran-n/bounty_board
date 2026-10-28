#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 23:07:12.613110
Revised: 2026/10/27 23:07:25.306836

AlertPictures through the Dispatcher: alerts about a tournament page carry
its best prize picture; alerts with their own picture, or about no page, are
left alone. Real database, fake site and channel.
"""

from bounty_board.application.alert_pictures import AlertPictures
from bounty_board.domain import alerts
from bounty_board.domain.alerts import Alert, AlertKind
from bounty_board.domain.prizes import PrizeTier
from tests.fakes import EVENTS_URL, REG_URL, page, product, regional

PLAYMAT = "https://img.test/playmat.webp"
"""The fake page's champion prize picture (``tests.fakes.PICTURES``)."""


def _tracked(wired) -> int:
    wired.source.pages = [page()]
    wired.source.regionals = {REG_URL: [regional()]}
    wired.check.run()
    [view] = wired.board.regionals()
    return view.id


def test_tournament_and_page_alerts_carry_the_champions_prize(wired):
    regional_id = _tracked(wired)
    about_tournament = Alert(AlertKind.REMINDER, "SOON", "detail", regional_id=regional_id)
    about_page = Alert(AlertKind.EVENT_CHANGED, "CHANGED", "detail", page_url=REG_URL)
    wired.dispatcher.dispatch([about_tournament])
    wired.dispatcher.dispatch([about_page])
    assert [m.image for m in wired.notifier.sent[-2:]] == [PLAYMAT, PLAYMAT]


def test_a_page_without_a_matching_prize_shows_its_first_picture(wired, uow):
    wired.source.prizes[REG_URL] = (PrizeTier("Champion", ("Trophy",)),)
    regional_id = _tracked(wired)
    [alert] = AlertPictures(uow).add([Alert(AlertKind.REMINDER, "SOON", "d", regional_id=regional_id)])
    assert alert.image == PLAYMAT  # the gallery's first, not claimed by any prize now


def test_alerts_with_their_own_picture_or_about_no_page_are_left_alone(wired, uow):
    _tracked(wired)
    own, unrelated = alerts.new_product(product()), alerts.test()
    assert AlertPictures(uow).add([own, unrelated]) == [own, unrelated]
    assert AlertPictures(uow).add([Alert(AlertKind.REMINDER, "x", "d", regional_id=999)])[0].image == ""
    other_page = Alert(AlertKind.EVENT_CHANGED, "x", "d", page_url=EVENTS_URL)
    assert AlertPictures(uow).add([other_page])[0].image == ""
