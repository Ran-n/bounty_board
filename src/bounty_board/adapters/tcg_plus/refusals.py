#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/28 09:29:56.063154
Revised: 2026/10/28 10:35:13.111108

TCG+ refusals in words. TCG+ refuses with message codes
(``EVEventAppliedUser002``, ``penaltyUserMessage``); none is ever shown as
it is:

- a code that means an outcome the app already knows (``OUTCOMES``) becomes
  that outcome: already entered, closed, cancelled, a step on the site;
- the codes a player meets entering or cancelling have the app's own words
  in every language (``OWN``, ``tcg_plus_refusal.*`` in the catalogs);
- any other code takes TCG+'s own text, from the catalog its website ships
  (``messages/<language>.json``, read from the site's script with
  ``scripts/tcg_plus_messages.py``), when TCG+ has it in the language in use
  (``TCG_PLUS_LANGUAGES``); its ``{{ name }}`` and ``%s`` placeholders are
  filled from the values TCG+ sends beside the code;
- in a language TCG+ has no text in, it reads "TCG+ turned this down for a
  reason the app has no words for yet", never another language's text;
  TCG+'s English is logged;
- a code in no catalog reads "a reason the app doesn't know yet", with the
  code; both are logged as warnings so the code can be given words.
"""

import json
import logging
import re
from collections.abc import Mapping
from functools import cache
from importlib import resources
from typing import Any

from bounty_board import i18n
from bounty_board.domain.store_entries import EntryOutcome
from bounty_board.i18n import t

logger = logging.getLogger("bounty_board.adapters.tcg_plus.refusals")

OUTCOMES: dict[str, EntryOutcome] = {
    "EVEventAppliedUser001": EntryOutcome.ALREADY_ENTERED,
    "ECEventApply002": EntryOutcome.ALREADY_ENTERED,
    "ECEventApply003": EntryOutcome.ALREADY_ENTERED,
    "EVEventAppliedUser002": EntryOutcome.TIME_CLASH,
    "EVAppliableEvent001": EntryOutcome.CLOSED,
    "ECEventApply006": EntryOutcome.CLOSED,
    "ECEventApply019": EntryOutcome.CLOSED,
    "ECEventOnTheDayReception003": EntryOutcome.EVENT_CANCELLED,
    "ESUserAgree001": EntryOutcome.NEEDS_SITE,
    "ESUserAgree002": EntryOutcome.NEEDS_SITE,
    "ECEventApply016": EntryOutcome.NEEDS_SITE,
    "ECEventApply031": EntryOutcome.NEEDS_SITE,
    "ECEventApply033": EntryOutcome.NEEDS_SITE,
    "EVUserCheckinCode002": EntryOutcome.NOT_ENTERED,
    "ECEventApply013": EntryOutcome.NEEDS_SITE,
}
"""Codes that mean an outcome of their own."""
OWN: dict[str, str] = {
    "penaltyUserMessage": "suspended",
    "ECEventOnTheDayReception005": "suspended",
    "ECEventApply024": "suspended",
    "ECEventApply015": "account_closed",
    "EVAgeLowerLimit001": "age",
    "ECEventApply011": "full",
    "ECEventOnTheDayReception002": "full",
    "ECEventOnTheDayReception004": "ended",
    "ECEventApply004": "series_limit",
    "ECEventApply005": "series_limit",
    "ECEventSeries001": "series_limit",
    "EVEventClass003": "series_limit",
    "ECEventApply025": "monthly_limit",
    "ECEventApply023": "ask_store",
    "ECEventApply014": "deck",
    "ECEventApply032": "deck",
    "ECEventApply017": "face_review",
    "ECEventApply018": "face_rejected",
    "ESEventAppply001": "try_later",
    "ECEventCancel001": "no_cancel",
    "EEEventCancel002": "no_cancel",
    "EEEventCancel001": "too_late_to_cancel",
    "EFEventCancelType001": "too_late_to_cancel",
    "EVPreQuestionnaire001": "answers_missing",
    "EVQuestionnaireFilledIn004": "answers_missing",
    "EVQuestionnaireFilledIn005": "answers_missing",
    "ECEventApply034": "answers_missing",
    "EEEventQuestionnaireResult003": "answers_missing",
    "EVQuestionnaireFilledIn002": "answer_too_long",
    "EVQuestionnaireFilledIn008": "answer_too_long",
    "EEEventQuestionnaireResult004": "answer_too_long",
    "EVQuestionnaireFilledIn006": "answer_number",
    "EVQuestionnaireFilledIn001": "questions_closed",
    "ECEventQuestionnaire002": "questions_closed",
    "ECEventQuestionnaire003": "questions_closed",
    "ECEventApply027": "judge",
    "ECEventApply012": "not_accepted",
    "errAlertMessage": "not_accepted",
    "requestNotAllowedMessage": "not_allowed",
    "forbiddenErrorMessage": "not_allowed",
    "unauthorizedErrorMessage": "not_allowed",
    "unexpectedAccessMessage": "not_allowed",
    "notFoundMessage": "not_found",
    "requestIsConflictMessage": "try_later",
    "requestTimeoutMessage": "try_later",
    "requestFailedMessage": "server",
    "serverErrorMessage": "server",
    "internalServerErrorMessage": "server",
    "programErrorMessage": "server",
    "unknownErrorMessage": "server",
}
"""Codes a player meets entering or cancelling, to their ``tcg_plus_refusal.*`` text."""
TCG_PLUS_LANGUAGES = ("en", "fr", "ja")
"""The app's languages TCG+ has a usable catalog in (its Spanish one is half English)."""
_DOUBLE_BRACES = re.compile(r"\{\{\s*(\w+)\s*\}\}")


def outcome(codes: list[str]) -> EntryOutcome | None:
    """The outcome the first code with one means; ``None`` when none has one."""
    return next((OUTCOMES[c] for c in codes if c in OUTCOMES), None)


def describe(code: str, values: Mapping[str, Any] | None = None) -> str:
    """The code in words, in the language in use (see the module's docstring)."""
    if code in OWN:
        return t(f"tcg_plus_refusal.{OWN[code]}")
    text = _catalog(i18n.language()).get(code)
    if text is not None:
        return _fill(text, values or {})
    english = _catalog(i18n.DEFAULT).get(code)
    if english is None:
        logger.warning("TCG+ refusal code %r has no text; shown as unknown", code)
        return t("tcg_plus_refusal.unknown", code=code)
    logger.warning("TCG+ refusal %r has no %s text (TCG+: %r); shown without words", code, i18n.language(), english)
    return t("tcg_plus_refusal.no_words", code=code)


def status(code: int) -> str:
    """An error answer that names no reason at all."""
    return t("tcg_plus_refusal.status", status=code)


def _fill(text: str, values: Mapping[str, Any]) -> str:
    """TCG+'s ``{{ name }}`` placeholders from ``values`` by name, its ``%s`` ones in order; a placeholder
    without a value reads "…"."""
    filled = _DOUBLE_BRACES.sub(lambda m: str(values.get(m.group(1), "…")), text)
    ordered = iter(values.values())
    return re.sub("%s", lambda _: str(next(ordered, "…")), filled)


@cache
def _catalog(code: str) -> dict[str, str]:
    if code not in TCG_PLUS_LANGUAGES:
        return {}
    path = resources.files("bounty_board.adapters.tcg_plus") / "messages" / f"{code}.json"
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (FileNotFoundError, ValueError) as ex:
        logger.error("TCG+ message catalog %r unreadable: %s", code, ex)
        return {}
