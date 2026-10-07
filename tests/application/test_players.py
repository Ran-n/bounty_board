#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 11:15:04.089701
Revised: 2026/10/05 14:30:46.323355

Saved players: add, edit field by field (validated), delete.
"""

import logging

import pytest

from bounty_board.application.players import InvalidPlayerField, Players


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
