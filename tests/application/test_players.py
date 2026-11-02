#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:04.089701
Revised: 2026/11/02 08:41:08.110678

Saved players: add, edit field by field (validated), delete.
"""

import logging

import pytest

from bounty_board.application.players import InvalidPlayerField, Players
from tests.fakes import REG_URL, page, regional


@pytest.fixture
def players(uow, clock):
    return Players(uow, clock)


def test_add_edit_and_list(players):
    ana = players.add()
    players.set_field(ana.id, "first_name", "  Ana ")
    players.set_field(ana.id, "bandai_id", "0123456789")
    players.set_field(ana.id, "username", " ana_lago ")
    players.set_field(ana.id, "phone_country", "es")
    [saved] = players.all()
    assert saved.first_name == "Ana" and saved.bandai_id == "0123456789"
    assert saved.username == "ana_lago" and saved.phone_country == "ES" and saved.phone_country_code == "+34"


def test_invalid_value_is_rejected_and_nothing_saved(players):
    ana = players.add()
    players.set_field(ana.id, "email", "ana@example.com")
    with pytest.raises(InvalidPlayerField, match="email"):
        players.set_field(ana.id, "email", "ana@example")
    assert players.all()[0].email == "ana@example.com"


def test_birth_date_in_the_future_uses_the_app_clock(players, clock):
    ana = players.add()
    with pytest.raises(InvalidPlayerField, match="future"):
        players.set_field(ana.id, "birth_date", f"{clock().year + 1}-01-01")
    players.set_field(ana.id, "birth_date", f"{clock().year - 20}-01-01")


def test_unknown_player(players):
    with pytest.raises(KeyError):
        players.set_field(404, "first_name", "Ghost")


def test_delete(players):
    ana, bo = players.add(), players.add()
    players.delete(ana.id)
    assert [p.id for p in players.all()] == [bo.id]


def test_personal_data_is_never_logged(players, caplog):
    ana = players.add()
    with caplog.at_level(logging.DEBUG):
        players.set_field(ana.id, "email", "secret.person@example.com")
    assert "secret.person" not in caplog.text and "email saved" in caplog.text


def test_going_marks_show_on_the_tournament_and_go_with_the_player(players, wired):
    wired.source.pages = [page()]
    wired.source.regionals = {REG_URL: [regional(), regional(organizer="B")]}
    wired.check.run()
    first, second = (v.id for v in wired.board.regionals())
    ana, bo = players.add(), players.add()
    players.set_going(first, ana.id, True)
    players.set_going(first, bo.id, True)
    players.set_going(second, bo.id, True)
    players.set_going(second, bo.id, False)
    assert {v.id: v.going for v in wired.board.regionals()} == {
        first: frozenset({ana.id, bo.id}),
        second: frozenset(),
    }
    players.delete(ana.id)
    assert {v.id: v.going for v in wired.board.regionals()}[first] == frozenset({bo.id})


def test_going_marks_are_logged_by_id_only(players, wired, caplog):
    wired.source.pages = [page()]
    wired.source.regionals = {REG_URL: [regional()]}
    wired.check.run()
    [v] = wired.board.regionals()
    ana = players.add()
    players.set_field(ana.id, "first_name", "Secretname")
    with caplog.at_level(logging.INFO, logger="bounty_board.application.players"):
        players.set_going(v.id, ana.id, True)
    assert f"player {ana.id} going to tournament {v.id}" in caplog.text and "Secretname" not in caplog.text


def test_switches_save_on_and_off(players):
    ana = players.add()
    assert players.set_switch(ana.id, "email_alerts", True).email_alerts is True
    assert players.set_switch(ana.id, "telegram_alerts", True).telegram_alerts is True
    players.set_switch(ana.id, "email_alerts", False)
    [saved] = players.all()
    assert saved.email_alerts is False and saved.telegram_alerts is True


@pytest.mark.regression
@pytest.mark.parametrize("name", ["email", "first_name", "nope"])
def test_switch_refuses_a_field_that_is_not_on_off(players, name):
    """``set_switch`` used to write a bool into any field it was given, a text field included."""
    ana = players.add()
    players.set_field(ana.id, "first_name", "Ana")
    with pytest.raises(ValueError, match="on/off"):
        players.set_switch(ana.id, name, True)
    assert players.all()[0].first_name == "Ana"


@pytest.mark.regression
@pytest.mark.parametrize("name", ["phone_country_code", "id", "email_alerts", "telegram_alerts", "nope"])
def test_set_field_rejects_names_that_are_not_editable_text_fields(players, name, caplog):
    """ "phone_country_code" (a property) raised a TypeError and "id"/"email_alerts" were saved as strings."""
    ana = players.add()
    with (
        caplog.at_level(logging.WARNING, logger="bounty_board.application.players"),
        pytest.raises(ValueError, match="not an editable text player field"),
    ):
        players.set_field(ana.id, name, "x")
    assert players.all()[0] == ana
    assert any(name in r.getMessage() for r in caplog.records)


def test_set_switch_rejection_is_logged(players, caplog):
    ana = players.add()
    with caplog.at_level(logging.WARNING, logger="bounty_board.application.players"), pytest.raises(ValueError):
        players.set_switch(ana.id, "email", True)
    assert any("email" in r.getMessage() for r in caplog.records)
