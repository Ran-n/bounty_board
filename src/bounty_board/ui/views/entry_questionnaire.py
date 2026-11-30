#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/21 18:24:53.594664
Revised: 2026/11/21 18:34:25.646242

A store event's questionnaire, answered in place of the entry chips: the
answers being given (``Form``, one question shown at a time) and the field
for each kind of question (``question_field``). The answers belong to that
one entry and are never saved.
"""

from collections.abc import Callable
from dataclasses import dataclass, field

import flet as ft

from bounty_board.domain.store_entries import Answer, Question, QuestionKind, Questionnaire, answered, missing_answers
from bounty_board.i18n import t

TEXT_WIDTH = 520
NUMBER_WIDTH = 160
"""Answer fields' widths in pixels: room for a sentence or two, and for a number."""


@dataclass
class Form:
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


def question_field(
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
                e.control.error = number_error(question, value)
                e.control.update()
            changed(qid, [value] if value else [])

        def submitted(e: ft.Event[ft.TextField]) -> None:
            if number_error(question, e.control.value or "") is None:
                advance()

        field_ = ft.TextField(
            value=values[0] if values else "",
            error=number_error(question, values[0]) if number and values else None,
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
        choices: list[ft.Control] = [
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


def number_error(question: Question, value: str) -> str | None:
    """Under a number field: "enter a number" while it holds something else; nothing while blank."""
    if not value.strip() or answered(Answer(question, (value,))):
        return None
    return t("entry.questionnaire_number")
