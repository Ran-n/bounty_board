#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.538978
Revised: 2026/11/08 14:11:51.255217

Entering store events from the app, shared by the Stores tab and the Map
tab's store panel: a "Register on TCG+:" label, then one chip per player
signed in to TCG+ (Players tab). A player not yet in reads as a button in the
accent colour ("+ name"); a registered one turns green ("✓ name registered"),
so you can see at a glance who is in. Clicking a chip registers the player;
clicking a registered one asks in place before withdrawing their entry.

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
from dataclasses import dataclass, field

import flet as ft

from bounty_board.application.board import StoreEventView
from bounty_board.application.failures import Source, failure_text
from bounty_board.application.ports.settings import SecretVaultError
from bounty_board.application.ports.site import SourceError
from bounty_board.application.ports.store_entries import SignedOutError, SignInWindowError
from bounty_board.application.services import AppServices
from bounty_board.domain.players import Player
from bounty_board.domain.store_entries import (
    Answer,
    EntryOutcome,
    EntryResult,
    Question,
    QuestionKind,
    Questionnaire,
    answered,
    missing_answers,
)
from bounty_board.i18n import format_date, t
from bounty_board.ui import themes
from bounty_board.ui import toolkit as tk
from bounty_board.ui.background import run_off_ui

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

TEXT_WIDTH = 520
NUMBER_WIDTH = 160
"""Answer fields' widths in pixels: room for a sentence or two, and for a number."""

type Slot = tuple[int, int]
"""(event ID, player ID)."""
type Action = Callable[[int, int], EntryResult | Questionnaire]
"""A TCG+ request for (player ID, event ID)."""


@dataclass
class _Form:
    """A questionnaire being answered for one player's entry."""

    questionnaire: Questionnaire
    values: dict[int, list[str]] = field(default_factory=dict)
    """Per question ID, what the user gave so far (the ticked options in the order ticked, for several)."""
    step: int = 0
    """Index of the question shown."""

    def move(self, by: int) -> bool:
        """Show the question ``by`` places on, kept within the questionnaire; whether another one is shown."""
        step = min(max(self.step + by, 0), len(self.questionnaire.questions) - 1)
        moved, self.step = step != self.step, step
        return moved

    def at_last(self) -> bool:
        return self.step >= len(self.questionnaire.questions) - 1

    def answers(self) -> tuple[Answer, ...]:
        """What was given, blank answers left out (an optional question left blank is not answered)."""
        given = ((q, self.values.get(q.id, [])) for q in self.questionnaire.questions)
        return tuple(Answer(q, tuple(values)) for q, values in given if any(v.strip() for v in values))

    def ready(self) -> bool:
        """Every required question answered, and every answer given a usable one: an optional number question
        holding text would otherwise be dropped on the way to TCG+."""
        given = self.answers()
        return not missing_answers(self.questionnaire.questions, given) and all(answered(a) for a in given)


class EntryActions:
    def __init__(self, page: ft.Page, services: AppServices, rerender: Callable[[], None]) -> None:
        self._page = page
        self._s = services
        self._rerender = rerender
        self._players: list[Player] = []
        """Saved players signed in to TCG+, in the Players tab's order."""
        self._confirming: set[Slot] = set()
        """Entries whose chip was clicked once: the next click withdraws."""
        self._answering: dict[Slot, _Form] = {}
        """Entries waiting for the event's questionnaire to be answered; at most one per event."""
        self._busy: set[Slot] = set()
        self._vault_notice = tk.FailureNotice(page)

    def refresh(self) -> None:
        """Re-read who is signed in; call before building cards."""
        try:
            accounts = self._s.entries.accounts()
        except SecretVaultError as ex:
            logger.error("TCG+ sessions unreadable: %s", ex)
            self._vault_notice.failed(failure_text(ex, Source.TCG_PLUS))
            accounts = {}
        else:
            self._vault_notice.succeeded()
        self._players = [p for p in self._s.players.all() if p.id in accounts]

    @property
    def players(self) -> list[Player]:
        """Players signed in to TCG+, in the Players tab's order."""
        return list(self._players)

    def entered_by(self, event_id: int, player_ids: frozenset[int]) -> bool:
        """Whether any of these players is entered in the event on TCG+; not read yet counts as not entered."""
        return any(self._s.entries.entered(player_id, event_id) is True for player_id in player_ids)

    def key(self, v: StoreEventView) -> tuple:
        """Everything the entry row of a card shows, for the card cache."""
        i = v.event.id
        return tuple(
            (
                p.id,
                p.handle,
                self._s.entries.entered(p.id, i),
                (i, p.id) in self._confirming,
                self._answering[i, p.id].step if (i, p.id) in self._answering else None,  # a new step redraws
                (i, p.id) in self._busy,
            )
            for p in self._players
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
        confirming = next((p for p in self._players if (e.id, p.id) in self._confirming), None)
        if confirming is not None:
            return [self._confirm(v, confirming)]
        answering = next((p for p in self._players if (e.id, p.id) in self._answering), None)
        if answering is not None:
            return [self._questionnaire(v, answering)]
        chips: list[ft.Control] = [
            ft.Text(t("entry.row_label"), size=12, color=tk.MUTED, tooltip=t("entry.row_tip")),
            *(self._chip(v, p) for p in self._players),
        ]
        return [ft.Row(chips, spacing=6, wrap=True, vertical_alignment=ft.CrossAxisAlignment.CENTER)]

    def _chip(self, v: StoreEventView, player: Player) -> ft.Chip:
        slot = (v.event.id, player.id)
        entered = bool(self._s.entries.entered(player.id, v.event.id))  # not read yet looks like not entered
        busy = slot in self._busy
        leading, text, colour, bgcolor, border = _chip_style(player, entered, busy)
        return ft.Chip(
            label=ft.Text(text, size=13, weight=ft.FontWeight.W_600, color=colour),
            leading=leading,
            bgcolor=bgcolor,
            selected_color=bgcolor,
            border_side=border,
            selected=entered,
            show_checkmark=False,
            disabled=busy,
            tooltip=t("entry.cancel_tip" if entered else "entry.register_player", name=player.handle),
            on_select=lambda _: self._ask(slot) if entered else self._run(v, player, self._s.entries.enter),
        )

    def _confirm(self, v: StoreEventView, player: Player) -> ft.Row:
        slot = (v.event.id, player.id)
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
        slot = (v.event.id, player.id)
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
                _field(question, form.values.get(question.id, []), busy, changed, lambda: self._step(slot, 1)),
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

    def _steps(self, slot: Slot, form: _Form, busy: bool) -> ft.Row:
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
        self._answering = {s: f for s, f in self._answering.items() if s[0] != slot[0]} | {slot: _Form(questionnaire)}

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
        slot = (v.event.id, player.id)
        answers = self._answering[slot].answers()

        def then(result: EntryResult) -> None:
            if result.outcome not in KEEP_ANSWERS:
                self._answering.pop(slot, None)

        self._run(v, player, lambda player_id, event_id: self._s.entries.register(player_id, event_id, answers), then)

    def _keep(self, slot: Slot) -> None:
        self._confirming.discard(slot)
        self._rerender()

    def _withdraw(self, v: StoreEventView, player: Player) -> None:
        self._confirming.discard((v.event.id, player.id))

        def then(result: EntryResult) -> None:
            if result.outcome is EntryOutcome.CANCEL_ON_SITE:
                self._open_window(v, player)

        self._run(v, player, self._s.entries.cancel, then)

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
        self._busy.add((v.event.id, player.id))
        self._rerender()
        e = v.event
        run_off_ui(
            self._page,
            REQUEST_THREAD,
            lambda: action(player.id, e.id),
            lambda result, error: self._answered(v, player, result, error, then),
            expected=ASKING_FAILURES,
            label=f"TCG+ request for player {player.id}, event {e.id}",
        )

    def _problem(self, player: Player, error: Exception) -> str:
        """A failed TCG+ request in words: signed out names the player, anything else is the source's failure."""
        if isinstance(error, SignedOutError):
            return t("entry.signed_out", name=player.handle)
        return failure_text(error, Source.TCG_PLUS)

    def _answered(
        self,
        v: StoreEventView,
        player: Player,
        result: EntryResult | Questionnaire | None,
        error: Exception | None,
        then: Callable[[EntryResult], None] | None,
    ) -> None:
        """On the page's loop: report what TCG+ answered, or why it did not."""
        self._busy.discard((v.event.id, player.id))
        if error is not None or result is None:
            tk.show_message(self._page, self._problem(player, error or RuntimeError("no answer")), error=True)
            if isinstance(error, SignedOutError):
                self.refresh()
        elif isinstance(result, Questionnaire):
            self._answer((v.event.id, player.id), result)
        else:
            self._report(v, player, result)
            if then is not None:
                then(result)
        self._rerender()

    def _open_window(self, v: StoreEventView, player: Player) -> None:
        """Cancel on the event's TCG+ page, in the TCG+ window; the chip waits until that window closes."""
        self._busy.add((v.event.id, player.id))
        over = tk.app_area(self._page)
        e = v.event
        run_off_ui(
            self._page,
            WINDOW_THREAD,
            lambda: self._s.entries.cancel_on_site(player.id, e.id, e.link, over),
            lambda result, error: self._cancelled(v, player, result, error),
            expected=(SignInWindowError, *ASKING_FAILURES),
            label=f"TCG+ cancel of player {player.id}, event {e.id} on the site",
        )

    def _cancelled(
        self, v: StoreEventView, player: Player, result: EntryResult | None, error: Exception | None
    ) -> None:
        """On the page's loop: report the cancel done in the TCG+ window, or why it could not be."""
        e = v.event
        self._busy.discard((e.id, player.id))
        if error is None and result is not None:
            self._report(v, player, result)
        else:
            in_browser = isinstance(error, SignInWindowError)
            problem = t("entry.window_failed") if in_browser else self._problem(player, error or RuntimeError())
            tk.show_message(self._page, problem, error=True)
            if in_browser:
                tk.open_url(self._page, self._s.browsers, e.link)
            if isinstance(error, SignedOutError):
                self.refresh()
        self._rerender()

    def _report(self, v: StoreEventView, player: Player, result: EntryResult) -> None:
        e = v.event
        named = result.outcome is EntryOutcome.TIME_CLASH and result.detail
        text = t(
            f"entry.outcome.{result.outcome}{'_named' if named else ''}",
            name=player.handle,
            store=e.store_name,
            when=format_date(e.starts_at, "weekday_day_month_time"),
            detail=result.detail,
        )
        tk.show_message(self._page, text, error=result.outcome not in GOOD)
        if result.outcome in FINISH_ON_SITE:
            tk.open_url(self._page, self._s.browsers, e.link)


def _field(
    question: Question,
    values: list[str],
    busy: bool,
    changed: Callable[[int, list[str]], None],
    advance: Callable[[], None],
) -> ft.Control:
    """One question as a form field under its title, filled with ``values``; every change goes to ``changed``.

    The title sits above every kind of field alike: as a text field's label, a long question wrapped inside
    the box. ``advance`` moves on to the next question: once a choice is picked, the one kind where a click is
    a whole answer, and on Enter in a number field holding a number or nothing; a text field takes Enter as a
    new line.
    """
    qid = question.id
    title = ft.Text(f"{question.title} *" if question.required else question.title, size=13)
    if question.kind in (QuestionKind.TEXT, QuestionKind.NUMBER):
        number = question.kind is QuestionKind.NUMBER

        def typed(e: ft.Event[ft.TextField]) -> None:
            value = e.control.value or ""
            if number:
                e.control.error = _number_error(question, value)
                e.control.update()
            changed(qid, [value] if value else [])

        def submitted(e: ft.Event[ft.TextField]) -> None:
            if _number_error(question, e.control.value or "") is None:
                advance()

        field_ = ft.TextField(
            value=values[0] if values else "",
            error=_number_error(question, values[0]) if number and values else None,
            multiline=not number,
            min_lines=1,
            max_lines=1 if number else 4,
            keyboard_type=ft.KeyboardType.NUMBER if number else ft.KeyboardType.MULTILINE,
            width=NUMBER_WIDTH if number else TEXT_WIDTH,
            disabled=busy,
            dense=True,
            autofocus=True,
            on_change=typed,
            on_submit=submitted if number else None,
        )
        return ft.Column([title, field_], spacing=4, tight=True)
    if question.kind is QuestionKind.SINGLE:
        choices = [
            ft.Radio(value=o, label=o, disabled=busy, visual_density=ft.VisualDensity.COMPACT) for o in question.options
        ]

        def picked(e: ft.Event[ft.RadioGroup]) -> None:
            value = e.control.value
            changed(qid, [value] if value else [])
            if value:
                advance()

        return ft.Column(
            [
                title,
                ft.RadioGroup(
                    ft.Column(choices, spacing=0, tight=True),
                    value=values[0] if values else None,
                    on_change=picked,
                ),
            ],
            spacing=2,
            tight=True,
        )
    ticked = list(values)

    def tick(option: str, on: bool) -> None:
        ticked[:] = [o for o in ticked if o != option] + ([option] if on else [])
        changed(qid, list(ticked))

    return ft.Column(
        [
            title,
            *(
                ft.Checkbox(
                    label=o,
                    value=o in values,
                    disabled=busy,
                    visual_density=ft.VisualDensity.COMPACT,
                    on_change=lambda e, o=o: tick(o, bool(e.control.value)),
                )
                for o in question.options
            ),
        ],
        spacing=0,
        tight=True,
    )


def _number_error(question: Question, value: str) -> str | None:
    """Under a number field: "enter a number" while it holds something else; nothing while blank."""
    if not value.strip() or answered(Answer(question, (value,))):
        return None
    return t("entry.questionnaire_number")


def _chip_style(
    player: Player, entered: bool, busy: bool
) -> tuple[ft.Control, str, str | None, str | None, ft.BorderSide]:
    """How a player's chip looks: leading control, label, label colour, background and border.

    Not entered reads as a button in the accent colour; entered is the theme's green status role (the NEW
    badge's), readable in every theme. A running request keeps the look, with a progress ring and "name…".
    """
    if entered:
        palette = themes.active()
        ink = palette.ink("new")
        leading: ft.Control = ft.Icon(ft.Icons.CHECK_CIRCLE, size=16, color=ink)
        text, colour, bgcolor = t("entry.registered_chip", name=player.handle), ink, palette.tint("new")
        border = ft.BorderSide(0, ft.Colors.TRANSPARENT, style=ft.BorderStyle.NONE)
    else:
        leading = ft.Icon(ft.Icons.PERSON_ADD_ALT_1, size=16, color=ft.Colors.PRIMARY)
        text, colour, bgcolor = player.handle, None, None
        border = ft.BorderSide(1, ft.Colors.PRIMARY)
    if busy:
        leading = ft.ProgressRing(width=12, height=12, stroke_width=2)
        text = t("entry.working", name=player.handle)
    return leading, text, colour, bgcolor, border
