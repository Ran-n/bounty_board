#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.691362
Revised: 2026/10/28 09:29:20.003278

When the app may try to enter a store event on TCG+, and what each outcome means.
"""

import datetime as dt

import pytest
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.domain.store_entries import (
    Answer,
    EntryConditions,
    EntryOutcome,
    Question,
    QuestionKind,
    Questionnaire,
    answered,
    entry_blocker,
    missing_answers,
)

NOW = dt.datetime(2026, 10, 8, 12, 0, tzinfo=dt.UTC)
PLAYED = Question(1, QuestionKind.SINGLE, "Have you played before?", True, ("Yes", "No"))
COMMENT = Question(2, QuestionKind.TEXT, "Anything to add?")
AGE = Question(3, QuestionKind.NUMBER, "Age", True)
DECKS = Question(4, QuestionKind.MULTIPLE, "Decks you play", True, ("Red", "Blue", "Green"))
QUESTIONS = (PLAYED, COMMENT, AGE, DECKS)


def test_an_open_event_with_nothing_special_can_be_tried():
    assert entry_blocker(EntryConditions(opens_at=NOW - dt.timedelta(days=1)), NOW) is None
    assert entry_blocker(EntryConditions(), NOW) is None


@pytest.mark.parametrize(
    ("conditions", "outcome"),
    [
        (EntryConditions(event_cancelled=True), EntryOutcome.EVENT_CANCELLED),
        (EntryConditions(at_store=True), EntryOutcome.AT_STORE),
        (EntryConditions(team=True), EntryOutcome.NEEDS_SITE),
        (EntryConditions(identity_check=True), EntryOutcome.NEEDS_SITE),
        (EntryConditions(questionnaire=Questionnaire(unsupported=True)), EntryOutcome.NEEDS_SITE),
        (EntryConditions(opens_at=NOW + dt.timedelta(minutes=1)), EntryOutcome.NOT_OPEN),
        (EntryConditions(appliable=False), EntryOutcome.CLOSED),
    ],
)
def test_each_blocker_says_why(conditions, outcome):
    assert entry_blocker(conditions, NOW).outcome is outcome


def test_a_cancelled_event_wins_over_every_other_reason():
    everything = EntryConditions(
        event_cancelled=True, at_store=True, team=True, appliable=False, opens_at=NOW + dt.timedelta(days=1)
    )
    assert entry_blocker(everything, NOW).outcome is EntryOutcome.EVENT_CANCELLED


def test_the_store_taking_entries_itself_wins_over_site_steps():
    site_step = Questionnaire(unsupported=True)
    assert entry_blocker(EntryConditions(at_store=True, questionnaire=site_step), NOW).outcome is EntryOutcome.AT_STORE


def test_a_questionnaire_the_app_can_show_doesnt_block():
    assert entry_blocker(EntryConditions(questionnaire=Questionnaire(QUESTIONS, "Thanks")), NOW) is None


def test_not_open_yet_is_told_apart_from_closed():
    later = EntryConditions(appliable=False, opens_at=NOW + dt.timedelta(hours=2))
    assert entry_blocker(later, NOW).outcome is EntryOutcome.NOT_OPEN
    assert entry_blocker(later, NOW + dt.timedelta(hours=3)).outcome is EntryOutcome.CLOSED


def test_the_opening_moment_itself_counts_as_open():
    assert entry_blocker(EntryConditions(opens_at=NOW), NOW) is None


@pytest.mark.parametrize("outcome", list(EntryOutcome))
def test_only_registered_waitlisted_and_already_entered_mean_entered(outcome):
    entered = (EntryOutcome.REGISTERED, EntryOutcome.WAITLISTED, EntryOutcome.ALREADY_ENTERED)
    assert outcome.entered is (outcome in entered)


def test_every_required_question_unanswered_is_missing_in_order():
    assert missing_answers(QUESTIONS, ()) == [PLAYED, AGE, DECKS]


def test_an_optional_question_left_blank_is_not_missing():
    given_ = (Answer(PLAYED, ("No",)), Answer(AGE, ("17",)), Answer(DECKS, ("Blue",)))
    assert missing_answers(QUESTIONS, given_) == []


@pytest.mark.parametrize(
    ("answer", "usable"),
    [
        (Answer(COMMENT, ("  ",)), False),
        (Answer(COMMENT, ("Hi\nthere",)), True),
        (Answer(PLAYED, ()), False),
        (Answer(PLAYED, ("Maybe",)), False),
        (Answer(PLAYED, ("Yes", "No")), False),
        (Answer(PLAYED, ("Yes",)), True),
        (Answer(AGE, ("seventeen",)), False),
        (Answer(AGE, ("-1.5",)), True),
        (Answer(AGE, ("17",)), True),
        (Answer(DECKS, ("Blue", "Red")), True),
        (Answer(DECKS, ("Blue", "Purple")), False),
    ],
)
def test_an_answer_counts_only_when_usable_for_its_question(answer, usable):
    assert answered(answer) is usable


def test_an_unusable_answer_leaves_its_question_missing():
    assert missing_answers((PLAYED,), (Answer(PLAYED, ("Maybe",)),)) == [PLAYED]


def _usable(question: Question) -> st.SearchStrategy[Answer]:
    match question.kind:
        case QuestionKind.SINGLE:
            values = st.sampled_from(question.options).map(lambda o: (o,))
        case QuestionKind.MULTIPLE:
            values = st.lists(st.sampled_from(question.options), min_size=1, unique=True).map(tuple)
        case QuestionKind.NUMBER:
            values = st.integers().map(lambda n: (str(n),))
        case _:
            values = st.text(min_size=1).filter(str.strip).map(lambda t: (t,))
    return values.map(lambda v: Answer(question, v))


@given(st.tuples(*(_usable(q) for q in QUESTIONS)), st.sets(st.sampled_from([COMMENT.id])))
def test_answers_covering_every_required_question_leave_none_missing(answers, skipped):
    kept = [a for a in answers if a.question.id not in skipped]
    assert missing_answers(QUESTIONS, kept) == []
