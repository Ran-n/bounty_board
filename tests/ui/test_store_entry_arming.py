#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:34:03.332309
Revised: 2026/11/21 18:34:28.473593

Arming a player's chip on a store event whose registration hasn't opened:
the alarm chip, arming and disarming in place, refusals, and the plain chip
once registration is open. On real data with a fake TCG+ underneath.
"""

import asyncio
import datetime as dt
import json

import flet as ft
import pytest

from bounty_board.application.ports.settings import tcg_plus_account, tcg_plus_token
from bounty_board.domain.store_entries import EntryConditions, Question, QuestionKind, Questionnaire
from bounty_board.i18n import format_date
from bounty_board.ui.views.stores import StoresView
from tests.fakes import HOME, MADRID, START, store_event
from tests.ui.conftest import run_now, walk

pytestmark = pytest.mark.ui

OPENS = START + dt.timedelta(hours=1)
LATER = dt.datetime(2026, 10, 11, 17, 0, tzinfo=MADRID)
WHEN = format_date(OPENS.astimezone(), "weekday_day_month_time")


@pytest.fixture
def opening(wired, settings, services, fake_page):
    """Event 1 opens for registration in an hour; event 2 opened already. "ran" is signed in to TCG+."""
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(
        store_event(1, opens_at=OPENS),
        store_event(2, store_id=30, store_name="Hobby Port", opens_at=START, starts_at=LATER),
    )
    wired.stores.update()
    wired.tcg_plus.conditions_for[1] = EntryConditions(opens_at=OPENS)
    player = services.players.add().id
    services.players.set_field(player, "username", "ran")
    wired.vault.set(tcg_plus_token(player), "token-1")
    wired.vault.set(tcg_plus_account(player), json.dumps({"name": "Ran", "id": "bnid-1"}))
    wired.entries._accounts = None
    fake_page.run_task.side_effect = run_now
    fake_page.launch_url = lambda url: asyncio.sleep(0)
    return wired


def _view(fake_page, services) -> StoresView:
    view = StoresView(fake_page, services)
    view.refresh()
    return view


def _chip(view, event_store: str) -> ft.Chip:
    """The player's chip on the store's event: Dragon Cards' comes first (it starts first), then Hobby Port's."""
    chips = [c for c in walk(view.control) if isinstance(c, ft.Chip) and c.label.value.startswith("ran")]
    assert len(chips) == 2
    return chips[0 if event_store == "Dragon Cards" else 1]


def _label(chip: ft.Chip) -> str:
    return chip.label.value


def _icon(chip: ft.Chip):
    return chip.leading.icon


def test_before_the_opening_the_chip_is_an_alarm(fake_page, services, opening):
    view = _view(fake_page, services)
    chip = _chip(view, "Dragon Cards")
    assert _label(chip) == "ran" and _icon(chip) == ft.Icons.ALARM and not chip.selected
    assert chip.tooltip == f"Enter ran the moment registration opens ({WHEN})"
    assert _icon(_chip(view, "Hobby Port")) == ft.Icons.PERSON_ADD_ALT_1  # already open: enters now


def test_a_click_arms_and_one_more_disarms_in_place(fake_page, services, opening):
    view = _view(fake_page, services)
    _chip(view, "Dragon Cards").on_select(None)
    chip = _chip(view, "Dragon Cards")
    assert _label(chip) == f"ran · {WHEN}" and _icon(chip) == ft.Icons.ALARM_ON and chip.selected
    assert chip.tooltip == f"Armed: ran is entered at {WHEN}. Click to disarm."
    assert services.auto_entries.armed(1) and opening.tcg_plus.calls == []  # nothing entered yet
    fake_page.show_dialog.reset_mock()
    chip.on_select(None)
    assert _label(_chip(view, "Dragon Cards")) == "ran" and not services.auto_entries.armed(1)
    fake_page.show_dialog.assert_not_called()  # no confirm step, no message: the chip says it


def test_an_event_asking_questions_is_refused_with_the_reason(fake_page, services, opening):
    asks = Questionnaire((Question(1, QuestionKind.TEXT, "Deck?", True),))
    opening.tcg_plus.conditions_for[1] = EntryConditions(opens_at=OPENS, questionnaire=asks)
    view = _view(fake_page, services)
    _chip(view, "Dragon Cards").on_select(None)
    message = fake_page.show_dialog.call_args.args[0].content.value
    assert "register ran by hand when it opens" in message
    assert _label(_chip(view, "Dragon Cards")) == "ran" and not services.auto_entries.armed(1)


def test_an_entered_player_keeps_the_green_chip(fake_page, services, opening):
    opening.tcg_plus.entries = {"bnid-1": {1}}
    services.entries.refresh()
    chip = _chip(_view(fake_page, services), "Dragon Cards")
    assert _label(chip) == "ran registered" and _icon(chip) == ft.Icons.CHECK_CIRCLE


def test_arming_needs_no_database_on_the_event_loop(fake_page, services, opening):
    """The chips read the arms from memory: the guarded unit of work fails the test on a database read here."""
    view = _view(fake_page, services)
    _chip(view, "Dragon Cards").on_select(None)
    view.refresh()
    assert _label(_chip(view, "Dragon Cards")).startswith("ran · ")
