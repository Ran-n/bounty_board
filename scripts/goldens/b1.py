#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/16 02:52:23.725569
Revised: 2026/12/16 02:52:23.725569

The differential goldens of batch B1 (``model/entries``, ``platform/tcg-plus`` write side, ``platform/sign-in``), read
by ``scripts/rust_goldens.py``.

Each golden runs a Python rule or parser over a corpus and writes what it computes, so the Rust port must compute
the same: what the TCG+ account makes of a questionnaire (the saved real one in ``tests/fixtures`` and generated
items), the answers as the site sends them (with the saved apply body), the account named in a session token, the
``Date`` header read as TCG+'s clock, a refusal's fields, codes and words, and every refusal code in words in every
language. The account's calls are answered in place (its ``_request``): nothing is sent. Values TCG+ sends beside a
code are written as ``[name, value]`` pairs, in the order sent; instants as microseconds since 1970 (UTC).

Over the ~200-line review size on purpose: each batch has exactly one goldens module (``scripts/goldens/<batch>.py``),
and most of this one is corpus data; its logic is a handful of short functions, one per golden.
"""

import datetime as dt
import json
import logging
from collections.abc import Callable
from pathlib import Path
from typing import Any

from bounty_board import i18n
from bounty_board.adapters.tcg_plus import account, refusals
from bounty_board.application.ports.site import SiteLayoutError
from bounty_board.domain.store_entries import Answer, Question, QuestionKind, Questionnaire

ROOT = Path(__file__).resolve().parent.parent.parent
FIXTURES = ROOT / "tests" / "fixtures"
EPOCH = dt.datetime(1970, 1, 1, tzinfo=dt.UTC)
EVENT = 6739627
KINDS = {
    QuestionKind.TEXT: "text",
    QuestionKind.NUMBER: "number",
    QuestionKind.SINGLE: "single",
    QuestionKind.MULTIPLE: "multiple",
}


def _fixture(name: str) -> Any:
    return json.loads((FIXTURES / name).read_text(encoding="utf-8"))


def _question(question: Question) -> dict[str, Any]:
    return {
        "id": question.id,
        "kind": KINDS[question.kind],
        "title": question.title,
        "required": question.required,
        "options": list(question.options),
    }


def _questionnaire(found: Questionnaire) -> dict[str, Any]:
    return {
        "questions": [_question(q) for q in found.questions],
        "intro": found.intro,
        "unsupported": found.unsupported,
    }


def _read(body: dict[str, Any]) -> dict[str, Any]:
    """What the account makes of a questionnaire answer (its ``success`` object), or the layout error it raises."""
    api = account.TcgPlusAccounts(None)  # type: ignore[arg-type]  # never sends: _request answers in place
    api._request = lambda *_args, **_kwargs: body  # noqa: SLF001
    try:
        return {"read": _questionnaire(api._questionnaire("token", EVENT))}  # noqa: SLF001
    except SiteLayoutError as ex:
        return {"error": str(ex)}


ITEMS: list[Any] = [
    {"id": 1, "type": 3, "title": "Deck?"},
    {"id": "7", "type": "4", "title": "Pick", "answer_list": ["A", 2, None, True], "required": 1},
    {"id": 7.9, "type": 5, "title": 12, "required": "yes"},
    {"id": True, "type": 2, "title": "Many", "answer_list": ["x"]},
    {"id": 3, "type": 6, "title": "Pull", "answer_list": ["a", "b"], "required": False},
    {"id": 4, "type": 8, "title": "Odd"},
    {"id": 4, "type": "x", "title": "Odd"},
    {"id": 4, "type": None, "title": "Odd"},
    {"id": 4, "type": "", "title": "Odd"},
    {"id": 4, "type": 0, "title": "Odd"},
    {"id": 4, "type": 3, "title": ""},
    {"id": 0, "type": 3, "title": "Zero"},
    {"id": "seven", "type": 3, "title": "Deck?"},
    {"id": [1], "type": 3, "title": "Deck?"},
    {"id": 5, "type": 3, "title": "Why", "sub_questions": [{"id": 6}]},
    {"id": 5, "type": 3, "title": "Why", "sub_questions": []},
    {"id": 5, "type": 4, "title": "Pick", "answer_list": []},
    {"id": 5, "type": 4, "title": "Pick", "answer_list": "A,B"},
    {"id": 5, "type": 3, "title": "Free", "answer_list": "A,B"},
    {"id": 5, "type": 3, "title": "Free", "answer_list": None},
    {"id": 5, "type": 4.7, "title": "Pick", "answer_list": [1.5, {"a": 1}, [2]]},
    "Deck?",
    None,
    [1, 2],
]
"""Questionnaire items, each read alone."""

BODIES: list[dict[str, Any]] = [
    {"items": []},
    {"items": None},
    {"items": "x"},
    {},
    {"items": [{"id": 2, "type": 3, "title": "B", "order": 2}, {"id": 1, "type": 3, "title": "A", "order": 1}]},
    {"items": [{"id": 2, "type": 3, "title": "B", "order": "2"}, {"id": 1, "type": 3, "title": "A"}]},
    {"items": [{"id": 2, "type": 3, "title": "B", "order": 1}, {"id": 1, "type": 3, "title": "A", "order": 1}]},
    {"items": [{"id": 1, "type": 9, "title": "Odd"}, {"id": 2, "type": 3, "title": "B"}], "questionnaire_summary": 5},
    {"items": [{"id": 1, "type": 3, "title": "A"}], "questionnaire_summary": "  Line one\nLine two \n"},
    {"items": [{"id": 1, "type": 3, "title": "A"}], "questionnaire_summary": None},
    {"items": [{"id": 1, "type": 3, "title": "A"}, "odd"]},
]
"""Whole questionnaire answers."""


def account_golden() -> dict[str, Any]:
    """The real questionnaire and the apply body the site sends for it, generated items and answers, tokens, and
    ``Date`` headers."""
    real = _fixture("tcg_plus_questionnaire.json")
    return {
        "questionnaire": {"answer": real, **_read(real["success"])},
        "apply": _fixture("tcg_plus_apply_answers.json"),
        "items": [{"item": item, **_read({"items": [item]})} for item in ITEMS],
        "bodies": [{"body": body, **_read(body)} for body in BODIES],
        "answers": _answers(),
        "tokens": _tokens(),
        "dates": _dates(),
    }


def _answers() -> list[dict[str, Any]]:
    decks = Question(3, QuestionKind.MULTIPLE, "Decks", True, ("Red", "Blue", "Green"))
    age = Question(12, QuestionKind.NUMBER, "Age")
    note = Question(1, QuestionKind.TEXT, 'Say "hi", ünïcode, 日本')
    corpus = [
        [],
        [Answer(age, ("17",)), Answer(decks, ("Green", "Red"))],
        [Answer(note, ("a,b", "c")), Answer(decks, ())],
    ]
    return [
        {
            "answers": [{"question": _question(a.question), "values": list(a.values)} for a in answers],
            "items": account.answer_items(answers),
        }
        for answers in corpus
    ]


def _jwt(payload: Any, pad: bool = False) -> str:
    import base64

    body = base64.urlsafe_b64encode(json.dumps(payload).encode()).decode()
    return f"eyJhbGciOiJIUzI1NiJ9.{body if pad else body.rstrip('=')}.c2lnbmF0dXJl"


def _tokens() -> list[dict[str, str]]:
    tokens = [
        _jwt({"bnid": {"userID": 42}}),
        _jwt({"bnid": {"userID": "abc-1"}}, pad=True),
        _jwt({"bnid": {"userID": None}}),
        _jwt({"bnid": {"userID": 1.5}}),
        _jwt({"bnid": {"userID": True}}),
        _jwt({"bnid": {"userID": "ü"}}),
        _jwt({"bnid": "x"}),
        _jwt({"user": 1}),
        _jwt([1]),
        "opaque",
        "a.!!!.c",
        "a.e30.c",
        "a..c",
        "",
    ]
    return [{"token": token, "id": account.account_id(token)} for token in tokens]


def _dates() -> list[dict[str, Any]]:
    headers = [
        "Sat, 21 Nov 2026 09:00:05 GMT",
        "Sat, 21 Nov 2026 09:00:05 +0200",
        "Sat, 21 Nov 2026 09:00:05 -0000",
        "21 Nov 2026 09:00:05 GMT",
        "Sat, 21 Nov 2026 09:00 GMT",
        "not a date",
        "",
    ]
    found = []
    for header in headers:
        clock = account._server_time(header)  # noqa: SLF001
        server = None if clock is None else (clock[0] - EPOCH) // dt.timedelta(microseconds=1)
        found.append({"header": header, "server": server})
    return found


ERRORS: list[dict[str, Any]] = [
    {},
    {"validations": {"term_of_use": ["agreeTermOfUse"]}},
    {"validations": {"privacy_policy": "x"}},
    {"validations": {"event": ['EVEventAppliedUser002|{"n": 1}']}},
    {"alert": "EVEventAppliedUser002"},
    {"exception": [{"message": "EVEventAppliedUser001"}]},
    {"validations": {"event": ["EVAppliableEvent001"]}},
    {"alert": "penaltyUserMessage"},
    {"validations": {"event": ['EVEventClass021|{"max": 32}']}},
    {"validations": {"event": ['EEEvent022|{"limit": 3}']}},
    {"validations": {"event": ["EEEvent022"]}},
    {"validations": {"event": ["EVEventClass021|not json"]}},
    {"validations": {"event": ["EVEventClass021|[1, 2]"]}},
    {"validations": {"event": ['EVEventClass021|{"max": 8} trailing']}},
    {"validations": {"event": ['EVEventClass021|{"b": 1, "a": 2, "b": 3}']}},
    {"validations": {"event": ["brandNewCode"]}},
    {"validations": {"some_field": []}},
    {"validations": {"b_field": [], "a_field": []}},
    {"message": "noSpacesCode"},
    {"message": "Server says no"},
    {"exception": [{"message": 'No routes found for "/x".'}]},
    {"alert": "errAlertMessage"},
    {"validations": {"a": ["ECEventApply011", "ECEventOnTheDayReception002"], "b": ["ECEventApply025"]}},
    {"exception": [{"message": 'No routes found for "/x".'}], "alert": "ECEventApply011"},
    {"validations": {"event": ["EEEventCancel001"]}},
    {"validations": {"event": ["EVUserCheckinCode002"]}},
    {"alert": 5, "validations": {"x": [7, None]}, "exception": [{"message": ""}, "odd", {"message": 3}]},
    {"alert": "", "message": None, "exception": None},
    {"validations": [1, 2]},
    {"validations": {"event": ["  ECEventApply011  |{}"]}},
    {"validations": {"event": ["1startsWithDigit", "has space"]}},
    {"validations": {"event": ["ECEventApply011", "ECEventApply011"]}},
]
"""Error bodies TCG+ might send."""


def refusals_golden() -> dict[str, Any]:
    """Each error body at a few statuses: its fields, codes, whether it means "no route", its outcome and its words
    in every language; and every code the app handles, plus a sample of TCG+'s catalog, in words in every language,
    with each set of values."""
    return {"errors": _errors(), "codes": _codes(), "fills": _fills()}


def _errors() -> list[dict[str, Any]]:
    found = []
    for status in (400, 404, 409):
        for error in ERRORS:
            refused = account._Refused(status, error)  # noqa: SLF001
            words = {}
            for language in i18n.LANGUAGES:
                i18n.choose(language)
                result = account._refusal(refused)  # noqa: SLF001
                words[language] = {"reason": refused.reason(), "outcome": result.outcome.value, "detail": result.detail}
            found.append({
                "status": status,
                "error": error,
                "fields": sorted(refused.fields),
                "codes": [[code, [[k, v] for k, v in values.items()]] for code, values in refused.codes],
                "no_route": refused.no_route,
                "words": words,
            })
    i18n.choose("en")
    return found


VALUE_SETS: list[dict[str, Any]] = [{}, {"z": None, "max": 8, "limit": 1.5, "n": True}]


def _codes() -> list[dict[str, Any]]:
    catalog = sorted(set(refusals._catalog("en")) | set(refusals._catalog("ja")))  # noqa: SLF001
    sample = catalog[::71] + [c for c in catalog if c in refusals._catalog("ja") and c not in refusals._catalog("en")]  # noqa: SLF001
    codes = list(dict.fromkeys([*refusals.OWN, *refusals.OUTCOMES, *sample, "EVEventClass021", "EEEvent022", "zzNew"]))
    found = []
    for code in codes:
        for values in VALUE_SETS:
            texts = {}
            for language in i18n.LANGUAGES:
                i18n.choose(language)
                texts[language] = refusals.describe(code, values)
            found.append({"code": code, "values": [[k, v] for k, v in values.items()], "texts": texts})
    i18n.choose("en")
    return found


def _fills() -> list[dict[str, Any]]:
    texts = [
        "plain",
        "{{ name }} and {{name}} and {{  other  }}",
        "{{{ name }}}",
        "{{ name } }",
        "{{ }}",
        "{{ na-me }}",
        "%s then %s then %s",
        "%%s and %s",
        "{{ max }} or %s",
        "{{ ünï }}",
    ]
    corpus = [{}, {"name": "Ana"}, {"name": "Ana", "max": 3, "ünï": "ok"}, {"b": 2, "a": 1}]
    return [
        {"text": text, "values": [[k, v] for k, v in values.items()], "filled": refusals._fill(text, values)}  # noqa: SLF001
        for text in texts
        for values in corpus
    ]


GOLDENS: dict[Path, Callable[[], Any]] = {
    Path("crates/platform/tcg-plus/goldens/account.json"): account_golden,
    Path("crates/platform/tcg-plus/goldens/refusals.json"): refusals_golden,
}

logging.getLogger("bounty_board.adapters.tcg_plus").setLevel(logging.CRITICAL)
