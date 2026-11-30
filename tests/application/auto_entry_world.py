#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:34:01.734650
Revised: 2026/11/21 18:34:27.995376

A store event opening an hour after the tests' start, two players signed in
to the fake TCG+ ("Alba" as Ran's account, "Lago" as Ana's) and the
automatic entries over them, with a sleep that moves the fake clock instead
of waiting. Shared by the automatic entry tests (fixture ``world`` in this
folder's ``conftest.py``).
"""

import datetime as dt
import json
from dataclasses import dataclass

from bounty_board.application.auto_entries import AutoEntries
from bounty_board.application.players import Players
from bounty_board.application.ports.settings import tcg_plus_account, tcg_plus_token
from bounty_board.domain.store_entries import (
    EntryConditions,
    EntryOutcome,
    EntryResult,
    Question,
    QuestionKind,
    Questionnaire,
)
from tests.fakes import HOME, START, store_event

OPENS = START + dt.timedelta(hours=1)
EVENT = 5
ASKS = Questionnaire((Question(11, QuestionKind.TEXT, "Deck name?", True),))
NOT_OPEN = EntryResult(EntryOutcome.NOT_OPEN)


@dataclass
class World:
    wired: object
    auto: AutoEntries
    clock: object
    ran: int
    ana: int
    allowed: list[bool]
    slept: list[float]
    uow: object

    def records(self):
        with self.uow() as uow:
            return [r for r in uow.notifications.recent(50) if r.kind == "auto_entry"]

    def posts(self) -> list[str]:
        return [name for action, name, _ in self.wired.tcg_plus.calls if action == "register"]


def _sign_in(wired, player_id: int, token: str, name: str, account_id: str) -> None:
    wired.vault.set(tcg_plus_token(player_id), token)
    wired.vault.set(tcg_plus_account(player_id), json.dumps({"name": name, "id": account_id}))


def make_world(wired, uow, clock, settings):
    settings.update(lambda s: setattr(s, "home", HOME))
    wired.store_source.returns(store_event(EVENT, opens_at=OPENS))
    wired.stores.update()
    players = Players(uow, clock)
    ran, ana = players.add().id, players.add().id
    players.set_field(ran, "username", "Alba")
    players.set_field(ana, "username", "Lago")
    _sign_in(wired, ran, "token-1", "Ran", "bnid-1")
    _sign_in(wired, ana, "token-2", "Ana", "bnid-2")
    wired.tcg_plus.conditions_for[EVENT] = EntryConditions(opens_at=OPENS)
    allowed, slept = [True], []

    def sleep(seconds: float) -> bool:
        slept.append(seconds)
        clock.advance(seconds=seconds)
        return False

    auto = AutoEntries(uow, wired.entries, wired.dispatcher, clock, allowed=lambda: allowed[0], sleep=sleep)
    return World(wired, auto, clock, ran, ana, allowed, slept, uow)


def at(world: World, moment: dt.datetime) -> None:
    world.clock.advance(seconds=(moment - world.clock()).total_seconds())


def armed_both(world: World) -> None:
    assert world.auto.arm(world.ran, EVENT) is None
    world.clock.advance(seconds=1)
    assert world.auto.arm(world.ana, EVENT) is None
