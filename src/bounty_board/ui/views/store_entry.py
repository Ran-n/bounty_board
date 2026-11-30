#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.538978
Revised: 2026/11/21 19:17:22.122064

Entering store events from the app, shared by the Stores tab and the Map
tab's store panel: a "Register on TCG+:" label, then one chip per player
signed in to TCG+ (Players tab). A player not yet in reads as a button in the
accent colour ("+ name"); a registered one turns green ("✓ name registered"),
so you can see at a glance who is in. Clicking a chip registers the player;
clicking a registered one asks in place before withdrawing their entry.

Before registration opens, each player's chip is an alarm ("⏰ name"): a
click arms them, so the app enters them by itself the second registration
opens (``AutoEntries``), and the chip then shows when ("⏰ name · Sat
10:00"); one more click disarms them, at once. An event the app couldn't
enter them in at the opening (a questionnaire, entries at the store) is
refused when arming, with the reason.

When the event asks a questionnaire first, the chip row turns into it, in
place: TCG+'s intro, then one question at a time under "Question n of N"
(text, number, one choice as radio buttons, several as checkboxes; required
ones marked "*"). Picking a one-choice answer moves on to the next question
by itself (Enter does in a number field); Previous and Next go back and
forth to check or change any answer. Under them, a Register button, dimmed
until every required question is answered, whichever question is shown, and
Back to return to the chips. The answers belong to that one entry: they are
not saved, and are dropped on Back, once entered, or when the app closes.
They stay on screen when TCG+ refuses them, to fix and send again.

Register only goes through when TCG+ allows it for the event; otherwise the
message says why, and opens the TCG+ page when the rest has to happen
there. A withdrawal TCG+ won't take from the app opens the event's TCG+
page in the app's TCG+ window, signed in as that player, to cancel there;
once that window closes, TCG+ is asked whether the entry is gone. With
nobody signed in, a Register button says where to sign in.

Requests to TCG+ run on a thread of their own: run in the click handler, they
froze the whole window until TCG+ answered. The chip shows "name…" meanwhile.
"""

import datetime as dt
import logging
from collections.abc import Callable
from dataclasses import dataclass

import flet as ft

from bounty_board.application.board import StoreEventView
from bounty_board.application.entry_text import outcome_text, problem_text
from bounty_board.application.failures import Source, failure_text
from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store_entries import SignedOutError, SignInWindowError
from bounty_board.application.services import AppServices
from bounty_board.domain.players import Player
from bounty_board.domain.store_entries import EntryOutcome, EntryResult, Questionnaire
from bounty_board.i18n import format_date, t
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui
from bounty_board.ui.views.entry_chips import arm_look, chip, entry_look
from bounty_board.ui.views.entry_habits import HabitButtons
from bounty_board.ui.views.entry_questionnaire import Form, question_field

logger = logging.getLogger("bounty_board.ui.views.store_entry")

FINISH_ON_SITE = {EntryOutcome.NEEDS_SITE, EntryOutcome.NEEDS_ADDRESS}
"""Outcomes after which the event's TCG+ page is opened to finish there."""
WINDOW_THREAD = "bounty-board-cancel-window"
REQUEST_THREAD = "bounty-board-entry"
ASKING_FAILURES = (SignedOutError, SourceError, SecretVaultError)
"""What a TCG+ request fails with in words of its own; anything else is a bug (logged in full)."""
GOOD = {
    EntryOutcome.REGISTERED,
    EntryOutcome.WAITLISTED,
    EntryOutcome.ALREADY_ENTERED,
    EntryOutcome.CANCELLED,
    EntryOutcome.CANCEL_ON_SITE,
    EntryOutcome.NOT_ENTERED,
}
"""Outcomes reported as news, not as a problem."""
KEEP_ANSWERS = {
    EntryOutcome.REFUSED,
    EntryOutcome.MISSING_ANSWERS,
    EntryOutcome.NEEDS_ADDRESS,
    EntryOutcome.TIME_CLASH,
}
"""Outcomes of sending a questionnaire after which it stays on screen: the user can fix something and send again."""

type Slot = tuple[int, int]
"""(event ID, player ID)."""
type Action = Callable[[int, int], EntryResult | Questionnaire]
"""A TCG+ request for (player ID, event ID)."""


@dataclass(frozen=True)
class EntryPlayers:
    """Who is signed in to TCG+ (the saved players, in the Players tab's order), and the credential store's error
    when the sessions could not be read (then nobody is shown as signed in)."""

    players: list[Player]
    vault_error: SecretVaultError | None


def read_entry_players(services: AppServices) -> EntryPlayers:
    """Read who is signed in to TCG+: the credential store and the database, so it runs on a worker."""
    try:
        accounts = services.entries.accounts()
    except SecretVaultError as ex:
        logger.error("TCG+ sessions unreadable: %s", ex)
        return EntryPlayers([], ex)
    return EntryPlayers([p for p in services.players.all() if p.stored_id in accounts], None)


class EntryActions:
    def __init__(
        self, page: ft.Page, services: AppServices, rerender: Callable[[], None], reread: Callable[[], None]
    ) -> None:
        self._page = page
        self._s = services
        self._rerender = rerender
        self._reread = reread
        """Reads the owning view's data again (who is signed in changed): the view's ``refresh``."""
        self._players: list[Player] = []
        """Saved players signed in to TCG+, in the Players tab's order."""
        self._confirming: set[Slot] = set()
        """Entries whose chip was clicked once: the next click withdraws."""
        self._answering: dict[Slot, Form] = {}
        """Entries waiting for the event's questionnaire to be answered; at most one per event."""
        self._busy: set[Slot] = set()
        self._vault_notice = tk.FailureNotice(page)
        self._habits = HabitButtons(page, services, rerender)

    def habits(self, v: StoreEventView) -> list[ft.Control]:
        """ "Enter *name* here every *weekday*" per signed-in player, for the event's open details."""
        return self._habits.buttons(v, self._players)

    def apply(self, found: EntryPlayers) -> None:
        """Show who is signed in, as the owning view read it (before its cards are built)."""
        if found.vault_error is None:
            self._vault_notice.succeeded()
        else:
            self._vault_notice.failed(failure_text(found.vault_error, Source.TCG_PLUS))
        self._players = found.players

    @property
    def players(self) -> list[Player]:
        """Players signed in to TCG+, in the Players tab's order."""
        return list(self._players)

    def entered_by(self, event_id: int, player_ids: frozenset[int]) -> bool:
        """Whether any of these players is entered in the event on TCG+; not read yet counts as not entered."""
        return any(self._s.entries.entered(player_id, event_id) is True for player_id in player_ids)

    def key(self, v: StoreEventView) -> tuple:
        """Everything the entry row (and the weekly shortcuts in its details) of a card shows, for the card cache."""
        i = v.event.id
        return (
            self._habits.key(i),
            *(
                (
                    p.stored_id,
                    p.handle,
                    self._s.entries.entered(p.stored_id, i),
                    (i, p.stored_id) in self._confirming,
                    self._answering[i, p.stored_id].step
                    if (i, p.stored_id) in self._answering
                    else None,  # a new step redraws
                    (i, p.stored_id) in self._busy,
                    p.stored_id in self._s.auto_entries.armed(i),
                )
                for p in self._players
            ),
        )

    def row(self, v: StoreEventView, now: dt.datetime) -> list[ft.Control]:
        """The entry row of an event card; nothing for events that can't be entered any more."""
        e = v.event
        if v.removed_at is not None or e.cancelled or v.is_past(now):
            return []
        if not self._players:
            return [
                ft.Row([
                    ft.FilledButton(
                        t("entry.register"),
                        icon=ft.Icons.HOW_TO_REG,
                        tooltip=t("entry.register_tip"),
                        on_click=lambda _: tk.show_message(self._page, t("entry.sign_in_first"), error=True),
                    )
                ])
            ]
        confirming = next((p for p in self._players if (e.id, p.stored_id) in self._confirming), None)
        if confirming is not None:
            return [self._confirm(v, confirming)]
        answering = next((p for p in self._players if (e.id, p.stored_id) in self._answering), None)
        if answering is not None:
            return [self._questionnaire(v, answering)]
        chips: list[ft.Control] = [
            ft.Text(t("entry.row_label"), size=12, color=tk.MUTED, tooltip=t("entry.row_tip")),
            *(self._chip(v, p, now) for p in self._players),
        ]
        return [ft.Row(chips, spacing=6, wrap=True, vertical_alignment=ft.CrossAxisAlignment.CENTER)]

    def _chip(self, v: StoreEventView, player: Player, now: dt.datetime) -> ft.Chip:
        slot = (v.event.id, player.stored_id)
        entered = bool(self._s.entries.entered(player.stored_id, v.event.id))  # not read yet looks like not entered
        busy = slot in self._busy
        opens = v.event.registration_opens_at
        if not entered and opens is not None and opens > now:
            return self._arm_chip(v, player, opens, busy)
        return chip(
            entry_look(player, entered, busy),
            entered,
            busy,
            t("entry.cancel_tip" if entered else "entry.register_player", name=player.handle),
            lambda _: self._ask(slot) if entered else self._run(v, player, self._s.entries.enter),
        )

    def _arm_chip(self, v: StoreEventView, player: Player, opens: dt.datetime, busy: bool) -> ft.Chip:
        """Before registration opens: arm the player to be entered at the opening, or disarm them."""
        armed = player.stored_id in self._s.auto_entries.armed(v.event.id)
        when = format_date(opens.astimezone(), "weekday_day_month_time")
        tip = t("entry.armed_tip" if armed else "entry.arm_tip", name=player.handle, when=when)
        return chip(arm_look(player, armed, busy, when), armed, busy, tip, lambda _: self._toggle_arm(v, player, armed))

    def _confirm(self, v: StoreEventView, player: Player) -> ft.Row:
        slot = (v.event.id, player.stored_id)
        busy = slot in self._busy
        palette = themes.active()
        danger = palette.role("danger")
        return ft.Row(
            [
                ft.Text(t("entry.confirm_cancel", name=player.handle), size=13),
                ft.FilledButton(
                    t("entry.cancel"),
                    icon=ft.Icons.EVENT_BUSY,
                    disabled=busy,
                    style=tk.coloured_button(danger, palette.on(danger)),
                    on_click=lambda _: self._withdraw(v, player),
                ),
                ft.TextButton(t("entry.keep"), disabled=busy, on_click=lambda _: self._keep(slot)),
            ],
            spacing=6,
            wrap=True,
            vertical_alignment=ft.CrossAxisAlignment.CENTER,
        )

    def _questionnaire(self, v: StoreEventView, player: Player) -> ft.Column:
        """The event's questionnaire in place of the chips: intro, the question shown with Previous and Next
        (when there are several), Register and Back."""
        slot = (v.event.id, player.stored_id)
        form = self._answering[slot]
        busy = slot in self._busy
        submit = ft.FilledButton(
            t("entry.questionnaire_submit"),
            icon=ft.Icons.HOW_TO_REG,
            on_click=lambda _: self._submit(v, player),
        )

        def gate() -> None:
            ready = form.ready()
            submit.disabled = busy or not ready
            submit.tooltip = None if ready else t("entry.questionnaire_required_tip")

        def changed(question_id: int, values: list[str]) -> None:
            form.values[question_id] = values
            gate()
            submit.update()

        gate()
        q = form.questionnaire
        question = q.questions[form.step]
        several = len(q.questions) > 1
        step = t("entry.questionnaire_step", n=form.step + 1, total=len(q.questions))
        return ft.Column(
            [
                ft.Text(t("entry.questionnaire_title", name=player.handle), size=13, weight=ft.FontWeight.W_600),
                *([ft.Text(q.intro, size=12, color=tk.MUTED)] if q.intro else []),
                *([ft.Text(step, size=12, color=tk.MUTED)] if several else []),
                question_field(question, form.values.get(question.id, []), busy, changed, lambda: self._step(slot, 1)),
                *([self._steps(slot, form, busy)] if several else []),
                ft.Row(
                    [
                        submit,
                        ft.TextButton(
                            t("entry.questionnaire_back"), disabled=busy, on_click=lambda _: self._back(slot)
                        ),
                    ],
                    spacing=6,
                ),
            ],
            spacing=8,
            tight=True,
        )

    def _steps(self, slot: Slot, form: Form, busy: bool) -> ft.Row:
        """Previous and Next, each dimmed where there is no question that way."""
        return ft.Row(
            [
                ft.TextButton(
                    t("entry.questionnaire_previous"),
                    icon=ft.Icons.CHEVRON_LEFT,
                    disabled=busy or form.step == 0,
                    on_click=lambda _: self._step(slot, -1),
                ),
                ft.TextButton(
                    t("entry.questionnaire_next"),
                    icon=ft.Icons.CHEVRON_RIGHT,
                    disabled=busy or form.at_last(),
                    on_click=lambda _: self._step(slot, 1),
                ),
            ],
            spacing=6,
        )

    # ------------------------------------------------------------- actions

    def _ask(self, slot: Slot) -> None:
        self._confirming = {s for s in self._confirming if s[0] != slot[0]} | {slot}
        self._answering = {s: f for s, f in self._answering.items() if s[0] != slot[0]}
        self._rerender()

    def _answer(self, slot: Slot, questionnaire: Questionnaire) -> None:
        """Show the questionnaire in place of the event's chips."""
        self._confirming = {s for s in self._confirming if s[0] != slot[0]}
        self._answering = {s: f for s, f in self._answering.items() if s[0] != slot[0]} | {slot: Form(questionnaire)}

    def _step(self, slot: Slot, by: int) -> None:
        """Show another question of the open questionnaire; nothing while it is being sent or past its ends."""
        form = self._answering.get(slot)
        if form is None or slot in self._busy or not form.move(by):
            return
        logger.debug(
            "questionnaire step %d of %d for player %d, event %d",
            form.step + 1,
            len(form.questionnaire.questions),
            slot[1],
            slot[0],
        )
        self._rerender()

    def _back(self, slot: Slot) -> None:
        self._answering.pop(slot, None)
        self._rerender()

    def _submit(self, v: StoreEventView, player: Player) -> None:
        slot = (v.event.id, player.stored_id)
        answers = self._answering[slot].answers()

        def then(result: EntryResult) -> None:
            if result.outcome not in KEEP_ANSWERS:
                self._answering.pop(slot, None)

        self._run(v, player, lambda player_id, event_id: self._s.entries.register(player_id, event_id, answers), then)

    def _keep(self, slot: Slot) -> None:
        self._confirming.discard(slot)
        self._rerender()

    def _withdraw(self, v: StoreEventView, player: Player) -> None:
        self._confirming.discard((v.event.id, player.stored_id))

        def then(result: EntryResult) -> None:
            if result.outcome is EntryOutcome.CANCEL_ON_SITE:
                self._open_window(v, player)

        self._run(v, player, self._s.entries.cancel, then)

    def _toggle_arm(self, v: StoreEventView, player: Player, armed: bool) -> None:
        """Arm or disarm the player away from the UI (arming reads the event from TCG+ first), the chip busy."""
        slot = (v.event.id, player.stored_id)
        self._busy.add(slot)
        self._rerender()
        auto = self._s.auto_entries

        def work() -> EntryResult | Questionnaire | None:
            if armed:
                auto.disarm(player.stored_id, v.event.id)
                return None
            return auto.arm(player.stored_id, v.event.id)

        def done(result: EntryResult | Questionnaire | None, error: Exception | None) -> None:
            if error is None and result is None:  # armed or disarmed: the chip shows it
                self._busy.discard(slot)
                self._rerender()
            else:
                self._answered(v, player, result, error, None)

        run_off_ui(
            self._page,
            REQUEST_THREAD,
            work,
            done,
            expected=ASKING_FAILURES,
            label=f"{'disarming' if armed else 'arming'} player {player.stored_id}, TCG+ event {v.event.id}",
        )

    def _run(
        self,
        v: StoreEventView,
        player: Player,
        action: Action,
        then: Callable[[EntryResult], None] | None = None,
    ) -> None:
        """Run ``action`` for the player away from the UI, the chip busy meanwhile; then report its outcome and
        hand it to ``then`` (not called when it failed, which is reported too), or show the questionnaire it
        handed back."""
        self._busy.add((v.event.id, player.stored_id))
        self._rerender()
        e = v.event
        run_off_ui(
            self._page,
            REQUEST_THREAD,
            lambda: action(player.stored_id, e.id),
            lambda result, error: self._answered(v, player, result, error, then),
            expected=ASKING_FAILURES,
            label=f"TCG+ request for player {player.stored_id}, event {e.id}",
        )

    def _problem(self, player: Player, error: Exception) -> str:
        return problem_text(error, player.handle)

    def _answered(
        self,
        v: StoreEventView,
        player: Player,
        result: EntryResult | Questionnaire | None,
        error: Exception | None,
        then: Callable[[EntryResult], None] | None,
    ) -> None:
        """On the page's loop: report what TCG+ answered, or why it did not."""
        self._busy.discard((v.event.id, player.stored_id))
        if error is not None or result is None:
            tk.show_message(self._page, self._problem(player, error or RuntimeError("no answer")), error=True)
            if isinstance(error, SignedOutError):
                self._reread()
        elif isinstance(result, Questionnaire):
            self._answer((v.event.id, player.stored_id), result)
        else:
            self._report(v, player, result)
            if then is not None:
                then(result)
        self._rerender()

    def _open_window(self, v: StoreEventView, player: Player) -> None:
        """Cancel on the event's TCG+ page, in the TCG+ window; the chip waits until that window closes."""
        self._busy.add((v.event.id, player.stored_id))
        over = tk.app_area(self._page)
        e = v.event
        run_off_ui(
            self._page,
            WINDOW_THREAD,
            lambda: self._s.entries.cancel_on_site(player.stored_id, e.id, e.link, over),
            lambda result, error: self._cancelled(v, player, result, error),
            expected=(SignInWindowError, *ASKING_FAILURES),
            label=f"TCG+ cancel of player {player.stored_id}, event {e.id} on the site",
        )

    def _cancelled(
        self, v: StoreEventView, player: Player, result: EntryResult | None, error: Exception | None
    ) -> None:
        """On the page's loop: report the cancel done in the TCG+ window, or why it could not be."""
        e = v.event
        self._busy.discard((e.id, player.stored_id))
        if error is None and result is not None:
            self._report(v, player, result)
        else:
            in_browser = isinstance(error, SignInWindowError)
            problem = t("entry.window_failed") if in_browser else self._problem(player, error or RuntimeError())
            tk.show_message(self._page, problem, error=True)
            if in_browser:
                tk.open_url(self._page, self._s.browsers, e.link)
            if isinstance(error, SignedOutError):
                self._reread()
        self._rerender()

    def _report(self, v: StoreEventView, player: Player, result: EntryResult) -> None:
        e = v.event
        tk.show_message(self._page, outcome_text(result, player.handle, e), error=result.outcome not in GOOD)
        if result.outcome in FINISH_ON_SITE:
            tk.open_url(self._page, self._s.browsers, e.link)
