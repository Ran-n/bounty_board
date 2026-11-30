#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/27 19:06:20.527448
Revised: 2026/11/21 18:34:27.307078

PlayerAlerts through the Dispatcher: each player gets, at their own address,
the alerts about the tournaments they're going to and the store events they're
entered in; nobody else's, and nothing about events nobody is in. Real
database, fake channels and TCG+.
"""

import logging
import threading

import pytest

from bounty_board.application.player_alerts import PlayerAlerts, _Recipient
from bounty_board.application.players import Players
from bounty_board.domain import alerts
from bounty_board.domain.alerts import Alert, AlertKind
from tests.fakes import HOME, REG_URL, page, regional, store_event


@pytest.fixture
def players(uow, clock):
    return Players(uow, clock)


@pytest.fixture
def tournament(wired):
    """A tracked tournament's ID."""
    wired.source.pages = [page()]
    wired.source.regionals = {REG_URL: [regional()]}
    wired.check.run()
    [view] = wired.board.regionals()
    return view.id


def _about_regional(regional_id: int) -> Alert:
    return Alert(AlertKind.REMINDER, "SOON: Regional", "detail", regional_id=regional_id)


def _player(players, email="", alerts_on=False, alert_email="", chat=""):
    p = players.add()
    for name, value in (("email", email), ("alert_email", alert_email), ("telegram_chat_id", chat)):
        if value:
            players.set_field(p.id, name, value)
    if alerts_on:
        players.set_switch(p.id, "email_alerts", True)
    if chat:
        players.set_switch(p.id, "telegram_alerts", True)
    return p


def test_a_player_going_gets_its_alert_by_email_and_telegram(wired, players, tournament):
    ana = _player(players, email="ana@x.test", alerts_on=True, chat="77")
    players.set_going(tournament, ana.id, True)
    result = wired.dispatcher.dispatch([_about_regional(tournament)])
    assert [a for a, _ in wired.player_email.sent_to] == ["ana@x.test"]
    assert [a for a, _ in wired.player_telegram.sent_to] == ["77"]
    channels = {d.channel for d in result.deliveries}
    assert {f"email → #{ana.id}", f"telegram → #{ana.id}"} <= channels
    [record] = wired.board.notifications()[:1]
    assert {d.channel for d in record.deliveries} >= {f"email → #{ana.id}"}


def test_another_alert_email_replaces_the_players_own(wired, players, tournament):
    ana = _player(players, email="ana@x.test", alerts_on=True, alert_email="parent@x.test")
    players.set_going(tournament, ana.id, True)
    wired.dispatcher.dispatch([_about_regional(tournament)])
    assert [a for a, _ in wired.player_email.sent_to] == ["parent@x.test"]


def test_only_their_own_events_and_only_players_who_asked(wired, players, tournament):
    going = _player(players, email="ana@x.test", alerts_on=True)
    _player(players, email="bo@x.test", alerts_on=True)  # not going
    quiet = _player(players, email="cy@x.test")  # going, but email alerts off
    players.set_going(tournament, going.id, True)
    players.set_going(tournament, quiet.id, True)
    wired.dispatcher.dispatch([_about_regional(tournament), alerts.test()])
    [(address, message)] = wired.player_email.sent_to
    assert address == "ana@x.test" and message.headlines == ("SOON: Regional",)  # the test alert is nobody's
    assert len(wired.notifier.sent[-1].headlines) == 2  # the main channel gets everything


def test_a_store_event_goes_to_the_players_entered_in_it(wired, players, settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(store_event(5), store_event(6))
    wired.stores.update()
    ana = _player(players, chat="77")
    wired.tcg_plus.entries = {"bnid-1": {5}}
    wired.entries.sign_in_with_token(ana.id, "token-1")
    wired.dispatcher.dispatch([alerts.store_reminder(store_event(5), 1), alerts.store_reminder(store_event(6), 1)])
    [(address, message)] = wired.player_telegram.sent_to
    assert address == "77" and len(message.headlines) == 1


def test_a_failed_player_delivery_is_reported_without_the_address(wired, players, tournament, caplog):
    ana = _player(players, chat="77")
    players.set_going(tournament, ana.id, True)
    wired.player_telegram.fail = "Forbidden: bot was blocked by the user"
    with caplog.at_level(logging.INFO, "bounty_board.application.player_alerts"):
        result = wired.dispatcher.dispatch([_about_regional(tournament)])
    [failure] = result.failures
    assert failure.channel == f"telegram → #{ana.id}" and "blocked" in failure.error
    assert wired.notifier.sent  # the main channel still went out
    assert not any("77" in r.getMessage() for r in caplog.records)


def _second_tournament(wired) -> int:
    wired.source.regionals = {REG_URL: [regional(), regional(organizer="B", date_text="November 7, 2026")]}
    wired.check.run()
    return next(v.id for v in wired.board.regionals() if v.regional.organizer == "B")


def test_players_sharing_a_chat_get_one_message_with_both_their_events(wired, players, tournament):
    other = _second_tournament(wired)
    ana, bo = _player(players, chat="77"), _player(players, chat=" 77 ")
    players.set_going(tournament, ana.id, True)
    players.set_going(other, bo.id, True)
    players.set_going(other, ana.id, True)  # both going to this one: still said once
    result = wired.dispatcher.dispatch([_about_regional(tournament), _about_regional(other)])
    [(address, message)] = wired.player_telegram.sent_to
    assert address == "77" and len(message.headlines) == 2
    labels = [d.channel for d in result.deliveries if d.channel.startswith("telegram")]
    assert labels == [f"telegram → #{ana.id}, #{bo.id}"]


def test_a_shared_chat_on_a_per_alert_channel_gets_each_alert_once_on_its_own(wired, players, tournament):
    other = _second_tournament(wired)
    ana, bo = _player(players, chat="77"), _player(players, chat="77")
    players.set_going(tournament, ana.id, True)
    players.set_going(other, ana.id, True)
    players.set_going(other, bo.id, True)
    wired.player_telegram.per_alert = True
    batch = [_about_regional(tournament), _about_regional(other)]
    result = wired.dispatcher.dispatch(batch)
    assert [(address, len(m.headlines)) for address, m in wired.player_telegram.sent_to] == [("77", 1), ("77", 1)]
    labels = [d.channel for d in result.deliveries if d.channel.startswith("telegram")]
    assert labels == [f"telegram → #{ana.id}, #{bo.id}"] * 2


def test_an_address_that_is_the_main_one_gets_nothing_more(wired, players, tournament):
    ana = _player(players, email="Me@X.test", alerts_on=True, chat="42")
    players.set_going(tournament, ana.id, True)
    wired.player_email.main, wired.player_telegram.main = "me@x.test", "42"
    wired.dispatcher.dispatch([_about_regional(tournament)])
    assert wired.player_email.sent_to == [] and wired.player_telegram.sent_to == []


def test_the_main_address_counts_only_while_its_channel_is_on(wired, players, tournament):
    ana = _player(players, chat="42")
    players.set_going(tournament, ana.id, True)
    wired.player_telegram.main, wired.player_telegram.enabled = "42", False
    wired.dispatcher.dispatch([_about_regional(tournament)])
    assert [a for a, _ in wired.player_telegram.sent_to] == ["42"]


def test_a_kept_chat_with_telegram_switched_off_gets_nothing(wired, players, tournament):
    ana = _player(players, chat="77")
    players.set_switch(ana.id, "telegram_alerts", False)
    players.set_going(tournament, ana.id, True)
    wired.dispatcher.dispatch([_about_regional(tournament)])
    assert wired.player_telegram.sent_to == []


def test_a_contact_without_its_channel_is_logged(uow, players, wired, tournament, settings, caplog):
    ana = _player(players, chat="77")
    players.set_going(tournament, ana.id, True)
    email_only = PlayerAlerts(uow, [wired.player_email], wired.entries)
    with caplog.at_level(logging.WARNING, "bounty_board.application.player_alerts"):
        assert email_only.send([_about_regional(tournament)], lambda batch: None, settings.current) == []
    assert any("no telegram channel" in r.getMessage() for r in caplog.records)


def test_a_test_reaches_every_contact_of_that_player_only(wired, players):
    ana = _player(players, email="ana@x.test", alerts_on=True, chat="42")
    _player(players, chat="77")
    wired.player_telegram.main = "42"  # the main chat too: a test checks the player's own address
    result = wired.dispatcher.test_player(ana.id)
    assert [a for a, _ in wired.player_email.sent_to] == ["ana@x.test"]
    assert [a for a, _ in wired.player_telegram.sent_to] == ["42"]
    assert wired.notifier.sent == []  # not your channels
    [record] = [n for n in wired.board.notifications() if n.kind == "test"]
    assert {d.channel for d in record.deliveries} == {d.channel for d in result.deliveries}


def test_a_test_to_a_player_with_nowhere_to_send_sends_nothing(wired, players):
    ana = _player(players, email="ana@x.test")  # email switched off
    assert wired.dispatcher.test_player(ana.id).deliveries == ()
    with pytest.raises(KeyError):
        wired.dispatcher.test_player(9999)


@pytest.mark.regression
def test_a_test_to_an_unknown_player_leaves_nothing_in_the_log(wired, players):
    """The test alert was logged before the player was looked up: a deleted player left an undelivered test."""
    with pytest.raises(KeyError):
        wired.dispatcher.test_player(9999)
    assert wired.board.notifications() == []


def test_a_test_skips_a_contact_without_its_channel_and_logs_it(uow, players, wired, settings, caplog):
    ana = _player(players, email="ana@x.test", alerts_on=True, chat="77")
    email_only = PlayerAlerts(uow, [wired.player_email], wired.entries)
    with caplog.at_level(logging.WARNING, "bounty_board.application.player_alerts"):
        sent = email_only.send_test(ana.id, [alerts.test()], lambda batch: batch[0], settings.current)
    assert [d.delivery.channel for d in sent] == [f"email → #{ana.id}"]
    assert [a for a, _ in wired.player_email.sent_to] == ["ana@x.test"]
    assert any("no telegram channel" in r.getMessage() for r in caplog.records)


def test_players_addresses_are_sent_to_side_by_side(wired, players, tournament, monkeypatch):
    ana, bo = _player(players, email="ana@x.test", alerts_on=True), _player(players, email="bo@x.test", alerts_on=True)
    for p in (ana, bo):
        players.set_going(tournament, p.id, True)
    barrier, send_to = threading.Barrier(2), wired.player_email.send_to

    def waiting(*args, **kwargs):
        barrier.wait(timeout=5)  # one address after the other would break the barrier
        send_to(*args, **kwargs)

    monkeypatch.setattr(wired.player_email, "send_to", waiting)
    result = wired.dispatcher.dispatch([_about_regional(tournament)])
    assert sorted(a for a, _ in wired.player_email.sent_to) == ["ana@x.test", "bo@x.test"]
    assert all(d.ok for d in result.deliveries)


@pytest.mark.regression
def test_a_players_name_is_never_in_a_delivery_label_or_the_log(wired, players, tournament, caplog):
    """The label was ``email → <username> #id``: the name went into the log (shipped as diagnostics) and the
    stored delivery."""
    ana = _player(players, email="ana@x.test", alerts_on=True)
    players.set_field(ana.id, "username", "secret_ana")
    players.set_going(tournament, ana.id, True)
    with caplog.at_level(logging.INFO):
        result = wired.dispatcher.dispatch([_about_regional(tournament)])
    assert f"email → #{ana.id}" in {d.channel for d in result.deliveries}
    assert "secret_ana" not in caplog.text and "ana@x.test" not in caplog.text
    assert f"email → #{ana.id} delivery sent" in caplog.text
    assert all("secret_ana" not in d.channel for n in wired.board.notifications() for d in n.deliveries)


@pytest.mark.regression
def test_a_lookup_failure_is_a_failed_delivery_and_the_main_channels_are_kept(wired, players, settings, caplog):
    """The players' lookup raised out of ``send`` (before ``deliver``'s own handling), so ``dispatch`` threw and
    the main channels' deliveries were never recorded."""
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(store_event(5))
    wired.stores.update()
    _player(players, chat="77")

    def broken(player_id, event_id):
        raise RuntimeError("tcg+ lookup bug")

    wired.entries.entered = broken
    with caplog.at_level(logging.ERROR, "bounty_board.application.player_alerts"):
        result = wired.dispatcher.dispatch([alerts.store_reminder(store_event(5), 1)])
    assert wired.player_telegram.sent_to == [] and wired.notifier.sent
    [failure] = result.failures
    assert (
        failure.channel == "players"
        and failure.error == "Something went wrong inside the app. The details are in the log."
    )
    record = next(r for r in caplog.records if r.name == "bounty_board.application.player_alerts")
    assert record.levelno == logging.ERROR and "tcg+ lookup bug" in caplog.text
    [saved] = [d for d in wired.board.notifications()[0].deliveries if not d.ok]
    assert saved.channel == "players"


def test_a_recipients_bug_is_a_failed_delivery_of_that_address_only(wired, players, tournament, caplog, monkeypatch):
    ana, bo = _player(players, email="ana@x.test", alerts_on=True), _player(players, chat="77")
    for p in (ana, bo):
        players.set_going(tournament, p.id, True)

    def broken(*args, **kwargs):
        raise RuntimeError("send bug")

    monkeypatch.setattr(wired.player_email, "send_to", broken)  # deliver() records this one itself
    with caplog.at_level(logging.ERROR, "bounty_board.application.batches"):
        result = wired.dispatcher.dispatch([_about_regional(tournament)])
    assert [a for a, _ in wired.player_telegram.sent_to] == ["77"]
    assert [d.channel for d in result.failures] == [f"email → #{ana.id}"]
    assert any(r.name == "bounty_board.application.batches" and r.levelno == logging.ERROR for r in caplog.records)


def test_a_recipient_whose_send_itself_raises_is_a_failed_delivery_and_the_others_are_kept(
    wired, players, tournament, caplog, monkeypatch
):
    ana, bo = _player(players, email="ana@x.test", alerts_on=True), _player(players, chat="77")
    for p in (ana, bo):
        players.set_going(tournament, p.id, True)
    real_send = _Recipient.send

    def send(self, alerts, compose, settings):
        if self.address == "ana@x.test":
            raise RuntimeError("recipient bug")
        return real_send(self, alerts, compose, settings)

    monkeypatch.setattr(_Recipient, "send", send)
    with caplog.at_level(logging.ERROR, "bounty_board.application.player_alerts"):
        result = wired.dispatcher.dispatch([_about_regional(tournament)])
    assert [a for a, _ in wired.player_telegram.sent_to] == ["77"]
    [failure] = result.failures
    assert failure.channel == f"email → #{ana.id}"
    assert failure.error == "Something went wrong inside the app. The details are in the log."
    [record] = [r for r in caplog.records if r.name == "bounty_board.application.player_alerts"]
    assert record.levelno == logging.ERROR and record.exc_info and "recipient bug" in str(record.exc_info[1])
    assert "ana@x.test" not in caplog.text


def test_an_automatic_entry_result_reaches_only_the_players_it_names(wired, players, settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(store_event(5))
    wired.stores.update()
    named = _player(players, chat="77")
    _player(players, chat="88")  # not armed for it
    wired.dispatcher.dispatch([alerts.auto_entry(store_event(5), ["Alba: entered."], [named.id])])
    [(address, message)] = wired.player_telegram.sent_to
    assert address == "77" and "AUTO-ENTRY" in message.headlines[0]
