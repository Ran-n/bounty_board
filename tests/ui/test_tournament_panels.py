#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/14 18:05:24.004354
Revised: 2026/11/15 00:19:01.124984

The panels a tournament's card and the Map panel share: what opens and closes them, and marking a player as
going, which rereads the tournaments (both views did this by hand before)."""

from types import SimpleNamespace
from unittest.mock import MagicMock

import flet as ft

from bounty_board.ui.views.tournament_panels import TournamentPanels, players_strip
from tests.ui.conftest import walk


def _panels(prizes=(), players=()):
    services = SimpleNamespace(players=MagicMock())
    changed, reread = MagicMock(), MagicMock()
    panels = TournamentPanels(MagicMock(), services, set(prizes), set(players), changed, reread)
    return panels, services, changed, reread


def test_the_prize_table_opens_and_closes_and_says_so():
    panels, _, changed, reread = _panels()
    assert not panels.prizes_open(7)
    panels.toggle_prizes(7)
    assert panels.prizes_open(7) and panels.prizes == {7}
    panels.toggle_prizes(7)
    assert not panels.prizes_open(7)
    assert changed.call_count == 2 and reread.call_count == 0


def test_the_players_strip_opens_and_closes_and_says_so():
    panels, _, changed, _ = _panels(players=[3])
    assert panels.players_open(3)
    panels.show_players(3, False)
    assert not panels.players_open(3)
    panels.show_players(4, True)
    assert panels.players_open(4) and panels.players == {4}
    assert changed.call_count == 2


def test_marking_a_player_as_going_saves_it_and_rereads_the_tournaments():
    panels, services, changed, reread = _panels()
    panels.set_going(7, 3, True)
    services.players.set_going.assert_called_once_with(7, 3, True)
    reread.assert_called_once_with()
    changed.assert_called_once_with()  # the chip shows the choice at once, while it is written


def test_a_going_choice_shows_before_it_is_saved_and_is_not_sent_twice(held_work):
    """While the write runs the chip shows the choice; a second click on it sends nothing (the write is not done)."""
    panels, services, _, _ = _panels()
    v = SimpleNamespace(id=7, going=frozenset({3}))
    panels.set_going(7, 3, False)
    assert panels.going(v) == frozenset()
    panels.set_going(7, 3, True)  # already writing that player: left to finish
    held_work.run()
    services.players.set_going.assert_called_once_with(7, 3, False)


def test_a_failed_going_write_is_told_and_the_tournaments_are_read_again():
    panels, services, _, reread = _panels()
    services.players.set_going.side_effect = RuntimeError("database is locked")
    panels.set_going(7, 3, True)
    assert reread.call_count == 1
    assert panels.going(SimpleNamespace(id=7, going=frozenset())) == frozenset()


def test_the_strip_closes_through_its_own_close_button():
    panels, _, changed, _ = _panels(players=[7])
    v = SimpleNamespace(id=7, going=frozenset())
    strip = players_strip(v, [], panels, MagicMock())
    close = next(c for c in walk(strip) if isinstance(c, ft.IconButton) and c.icon == ft.Icons.CLOSE)
    close.on_click(None)
    assert not panels.players_open(7) and changed.call_count == 1
