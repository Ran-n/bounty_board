#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.386297
Revised: 2026/11/21 18:34:22.547380

``TcgPlusAccountApi`` for Bandai TCG+: the calls its own website makes for a
signed-in player, read from that site's code. The user signs in on the TCG+
site itself (Bandai Namco ID only sends players back to its own registered
pages), then hands the app the session token; these are the calls that token
then drives:

- ``GET  /api/user/profile`` → who the token belongs to (``player_name``);
- ``GET  /api/user/register/refresh_token`` → a fresh ``user_token``;
- ``GET  /api/user/event/{id}`` and ``.../before_application_questionnaire`` → entry conditions and the
  questions asked before entering (``items``, each with its ``type`` from master data ``input_type_en``);
- ``POST /api/user/event/apply/{id}`` with the answers (``questionnaire_items``) → entered (``team_status``
  "alternate winning" = waiting list), or ``not_registered_address``;
- ``DELETE /api/user/{id}/register`` → entry withdrawn;
- ``GET  /api/user/my/event?selected_tab=1`` → the events entered.

Every call carries the API version the site's script asks for
(``X-Accept-Version: v1``). Since October 2026 TCG+ only routes the withdraw
call for that version: without it, the answer is a 404 "no route". A cancel
tries the entry's own ``id`` from the entry list (next to the event's ``event_id``)
first, then the event's ID; when neither has a route, the user is sent to the TCG+ page to cancel there. An ID
that belongs to another entry (an entry ``id`` equal to another entry's ``event_id``, or the event's ID equal
to another entry's own ``id``) is never used, so a cancel can't withdraw the wrong entry. Reads (GET) that
failed for a moment are tried again (``http_retry``); writes are sent once.

The token travels in the ``X-Authentication`` header. It is a JWT whose
payload names the Bandai Namco ID (``bnid.userID``), read without checking
the signature only to tell accounts apart. A refusal comes as
``{"error": {"code": 400, "validations": {...}}}``, each validation being
``"messageCode|{json}"``; ``refusals`` turns the codes into an outcome of
their own (new terms, already entered, an entry in another event within two
hours) or into words, never showing a bare code.
Each answer goes as ``{"id": "<question id>", "answer": ..., "title": <question title>}``, sorted by id:
the option's text for a choice, the ticked options joined with "," for several, the typed text otherwise
(read from the site's ``sendAnswer``; TCG+ accepted it live on 2026-10-28). A question type the app doesn't
know, or follow-up questions (``sub_questions``, which depend on earlier answers), leave the whole
questionnaire to the TCG+ site.
Tokens are never logged; answers are counted, never logged.

Each answer's ``Date`` header and when it arrived are kept per thread (``server_clock``), so the automatic
entries can send at the opening second by TCG+'s own clock: a thread reading it gets its own last answer's,
never another thread's.
"""

import base64
import binascii
import datetime as dt
import email.utils
import json
import logging
import re
import threading
from collections.abc import Iterator, Sequence
from typing import Any

import httpx

from bounty_board.adapters import http_retry
from bounty_board.adapters.http_errors import one_line
from bounty_board.adapters.http_identity import USER_AGENT
from bounty_board.adapters.tcg_plus import refusals
from bounty_board.adapters.tcg_plus.parser import clean_text, moment, whole_number
from bounty_board.adapters.tcg_plus.source import ONE_PIECE_EN
from bounty_board.application.ports.site import RefusedError, SiteLayoutError, SourceError
from bounty_board.application.ports.store_entries import SignedOutError
from bounty_board.domain.store_entries import (
    Answer,
    EntryConditions,
    EntryOutcome,
    EntryResult,
    Question,
    QuestionKind,
    Questionnaire,
    TcgPlusAccount,
)

logger = logging.getLogger("bounty_board.adapters.tcg_plus.account")

API_BASE_URL = "https://api.bandai-tcg-plus.com/api"
AUTH_HEADER = "X-Authentication"
VERSION_HEADERS = {"X-Accept-Version": "v1"}
"""The API version the site's script asks for with every call; some routes (the withdraw) exist only in it."""
CANCEL_REASON = 4
"""What the TCG+ site sends when a player cancels their own entry."""
BLOCKED_STATUSES = {403, 429}
"""Answers that, without JSON, come from TCG+'s firewall or rate limit rather than its API."""
WAITING_LIST = "alternate winning"
ENTRIES_PAGE = 100
MAX_ENTRY_PAGES = 5
TERMS = {"term_of_use", "privacy_policy"}
CODE = re.compile(r"[A-Za-z][A-Za-z0-9_]*")
"""What a TCG+ message code looks like (``EVEventAppliedUser002``, ``penaltyUserMessage``); anything else is a
sentence."""
INPUT_TYPES = {
    2: QuestionKind.MULTIPLE,
    3: QuestionKind.TEXT,
    4: QuestionKind.SINGLE,
    5: QuestionKind.NUMBER,
    6: QuestionKind.SINGLE,
}
"""Question ``type`` (master data ``input_type_en``: checkbox, textarea, radio, number, pulldown) to its kind;
a pulldown is shown as a single choice too."""


class _Refused(RefusedError):
    """TCG+ answered with an error body."""

    def __init__(self, status: int, error: dict[str, Any]) -> None:
        super().__init__(f"HTTP {status}")
        self.status = status
        self.error = error

    @property
    def fields(self) -> set[str]:
        """Fields TCG+ found fault with, e.g. ``{"term_of_use"}``."""
        raw = self.error.get("validations")
        return {str(name) for name in raw} if isinstance(raw, dict) else set()

    @property
    def codes(self) -> list[tuple[str, dict[str, Any]]]:
        """TCG+'s message codes, each with the values sent beside it: its alert, each validation's
        (``"code|{json}"``), and exception messages."""
        found = [str(self.error["alert"])] if self.error.get("alert") else []
        raw = self.error.get("validations")
        for messages in raw.values() if isinstance(raw, dict) else ():
            found += [str(m) for m in (messages if isinstance(messages, list) else [messages])]
        found += [
            str(e["message"]) for e in self.error.get("exception") or [] if isinstance(e, dict) and e.get("message")
        ]
        return [_code(m) for m in found]

    @property
    def no_route(self) -> bool:
        """TCG+ has no such address at all (404 with no fields at fault), rather than refusing the request."""
        return self.status == 404 and not self.fields

    def reason(self) -> str:
        """The refusal in words (``refusals``): TCG+'s message codes, else the faulty fields, else its status.
        Never a bare code, and never TCG+'s own sentences (server internals, in English): those are logged."""
        found = [*self.codes, *([(str(self.error["message"]), {})] if self.error.get("message") else [])]
        codes = [(c, v) for c, v in found if CODE.fullmatch(c)]
        sentences = [c for c, _ in found if not CODE.fullmatch(c)]
        if sentences:
            logger.warning("TCG+ answered HTTP %d with %s", self.status, sentences)
        codes = codes or [(f, {}) for f in sorted(self.fields)]
        if not codes:
            return refusals.status(self.status)
        return " ".join(dict.fromkeys(refusals.describe(code, values) for code, values in codes))


class TcgPlusAccounts:
    def __init__(self, http: httpx.Client) -> None:
        self._http = http
        self._app_version = ""
        self._clock = threading.local()
        """Per thread, (TCG+'s time, the PC's UTC time on arrival) of its last answer; unset before any."""

    def renew(self, token: str) -> str:
        return _field(self._request("GET", "/user/register/refresh_token", token=token), "user_token")

    def account(self, token: str) -> TcgPlusAccount:
        profile = self._request("GET", "/user/profile", token=token)
        return TcgPlusAccount(_find_text(profile, "player_name"), account_id(token))

    def conditions(self, token: str, event_id: int) -> EntryConditions:
        event = self._request("GET", f"/user/event/{event_id}", token=token).get("event")
        if not isinstance(event, dict):
            raise SiteLayoutError(f"TCG+ event {event_id}: no event in the answer")
        try:
            opens_at = moment(event.get("apply_start_datetime"))
        except ValueError as ex:
            raise SiteLayoutError(f"TCG+ event {event_id}: unreadable registration opening ({ex})") from ex
        return EntryConditions(
            at_store=bool(event.get("no_use_tcg_plus")),
            event_cancelled=bool(event.get("is_canceled")),
            team=whole_number(event.get("team_count")) > 1,
            identity_check=any(
                bool(event.get(k)) for k in ("is_mynumber_auth_entry", "event_application_face_recognition_setting")
            ),
            questionnaire=self._questionnaire(token, event_id),
            appliable=bool(event.get("is_appliable_by_user", True)),
            opens_at=opens_at,
        )

    def register(self, token: str, event_id: int, answers: Sequence[Answer] = ()) -> EntryResult:
        payload = {
            "questionnaire_items": answer_items(answers),
            "pref_code_for_add_points": None,
            "app_version": self._version(),
        }
        try:
            body = self._request("POST", f"/user/event/apply/{event_id}", token=token, json=payload)
        except _Refused as ex:
            return _refusal(ex)
        if body.get("not_registered_address") is True:
            return EntryResult(EntryOutcome.NEEDS_ADDRESS)
        waiting = body.get("team_status") == WAITING_LIST
        return EntryResult(EntryOutcome.WAITLISTED if waiting else EntryOutcome.REGISTERED)

    def cancel(self, token: str, event_id: int) -> EntryResult:
        for target in self._cancel_targets(token, event_id):
            result = self._withdraw(token, target)
            if result is not None:
                return result
        logger.warning("TCG+ event %d: no cancel route for any of its IDs; cancel on the site", event_id)
        return EntryResult(EntryOutcome.CANCEL_ON_SITE)

    def entered(self, token: str) -> set[int]:
        return {i for i in (_event_id(e) for e in self._my_events(token)) if i is not None}

    def server_clock(self) -> tuple[dt.datetime, dt.datetime] | None:
        return getattr(self._clock, "last", None)

    # ------------------------------------------------------------- internals

    def _withdraw(self, token: str, target: int) -> EntryResult | None:
        """Withdraw by one ID; ``None`` when TCG+ has no route for it."""
        try:
            self._request("DELETE", f"/user/{target}/register", token=token, json={"cancel_reason": CANCEL_REASON})
        except _Refused as ex:
            if not ex.no_route:
                return _refusal(ex)
            logger.info("TCG+ has no cancel route for ID %d", target)
            return None
        return EntryResult(EntryOutcome.CANCELLED)

    def _cancel_targets(self, token: str, event_id: int) -> list[int]:
        """The IDs a cancel tries, in order: the event's entry's own ``id`` on the entry list when it differs from
        the event's, then the event's ID (the only one when the entry list doesn't show the event, or can't be read).

        An ID that belongs to another entry is left out (an entry ID that is another entered event's ID, the
        event's ID that is another entry's own ``id``), so a cancel never hits another entry.
        """
        try:
            entries = [e for e in self._my_events(token) if isinstance(e, dict)]
        except SignedOutError:
            raise  # the withdraw would be refused the same way
        except SourceError as ex:  # the entry list is only a safety check: the withdraw may work
            logger.warning("TCG+ event %d: entry list unreadable (%s); trying the event's ID alone", event_id, ex)
            return [event_id]
        events = {i for i in (_event_id(e) for e in entries) if i is not None}
        own = {whole_number(e.get("id")) for e in entries if _event_id(e) == event_id}
        others = {whole_number(e.get("id")) for e in entries if _event_id(e) != event_id}
        targets = sorted(i for i in own if i and i not in events)
        if event_id in others:
            logger.warning("TCG+ event %d is the entry ID of another entry; not used to cancel", event_id)
        else:  # never among the targets: those leave out every entered event's ID, this one included
            targets.append(event_id)
        return targets

    def _my_events(self, token: str) -> Iterator[Any]:
        """The upcoming entries on TCG+, page by page."""
        for number in range(MAX_ENTRY_PAGES):
            params = {
                "selected_tab": 1,
                "game_title_id": ONE_PIECE_EN,
                "limit": ENTRIES_PAGE,
                "offset": number * ENTRIES_PAGE,
            }
            body = self._request("GET", "/user/my/event", token=token, params=params)
            events = body.get("events")
            if not isinstance(events, list):
                raise SiteLayoutError("TCG+ entries: no event list in the answer")
            yield from events
            if not events or (number + 1) * ENTRIES_PAGE >= whole_number(body.get("total")):
                return
        logger.warning("TCG+: more than %d entries; read only those", MAX_ENTRY_PAGES * ENTRIES_PAGE)

    def _questionnaire(self, token: str, event_id: int) -> Questionnaire:
        try:
            body = self._request("GET", f"/user/event/{event_id}/before_application_questionnaire", token=token)
        except _Refused as ex:
            if ex.status == 404:
                logger.debug("TCG+ event %d has no questionnaire", event_id)
                return Questionnaire()
            logger.warning("TCG+ questionnaire of event %d refused: %s", event_id, ex.reason())
            raise
        items = body.get("items")
        if not isinstance(items, list) or not items:
            return Questionnaire()
        logger.info("TCG+ event %d has a questionnaire (%d questions)", event_id, len(items))
        questions, unsupported = [], False
        for item in sorted(items, key=lambda i: whole_number(i.get("order")) if isinstance(i, dict) else 0):
            question = _question(event_id, item)
            if question is None:
                unsupported = True
            else:
                questions.append(question)
        intro = str(body.get("questionnaire_summary") or "").strip()  # line breaks kept: it can run to paragraphs
        return Questionnaire(tuple(questions), intro, unsupported)

    def _version(self) -> str:
        """The TCG+ app version its site sends with every entry (from its master data, read once)."""
        if not self._app_version:
            body = self._request("GET", "/masterdata")
            try:
                self._app_version = str(body["master"]["app_version"][0]["value"])
            except (KeyError, IndexError, TypeError) as ex:
                raise SiteLayoutError(f"TCG+ master data: no app version ({ex!r})") from ex
        return self._app_version

    def _request(self, method: str, path: str, token: str | None = None, **kwargs: Any) -> dict[str, Any]:
        """The ``success`` object of a TCG+ answer.

        Raises ``SignedOutError`` (401), ``_Refused`` (other error answers), ``SourceError`` (network, or a
        403 / 429 / 5xx page that isn't JSON: a firewall or maintenance page, not a change of the API) or
        ``SiteLayoutError`` (not the expected JSON).
        """
        headers = {"User-Agent": USER_AGENT, **VERSION_HEADERS}
        if token is not None:
            headers[AUTH_HEADER] = token
        try:
            response = http_retry.send(self._http, method, API_BASE_URL + path, headers=headers, timeout=30, **kwargs)
        except httpx.HTTPError as ex:
            logger.warning("TCG+ %s %s failed: %s", method, path, one_line(ex))
            raise SourceError(f"TCG+: {one_line(ex)}") from ex
        self._clock.last = _server_time(response.headers.get("date"))
        if response.status_code == 401:
            raise SignedOutError("TCG+ no longer accepts the session")
        try:
            body = response.json() if response.content else {}
        except ValueError as ex:
            status = response.status_code
            if status in BLOCKED_STATUSES or status >= 500:
                logger.warning("TCG+ %s %s: HTTP %d, not JSON (a firewall or maintenance page)", method, path, status)
                raise SourceError(f"TCG+ {path}: HTTP {status}, not JSON") from ex
            raise SiteLayoutError(f"TCG+ {path}: HTTP {status}, not JSON") from ex
        if response.status_code == 204:
            return {}
        if response.is_success and not isinstance(body, dict):
            raise SiteLayoutError(f"TCG+ {path}: unexpected answer")
        if not response.is_success or "success" not in body:
            error = body.get("error") if isinstance(body, dict) else None
            logger.info("TCG+ %s %s refused: HTTP %d", method, path, response.status_code)
            raise _Refused(response.status_code, error if isinstance(error, dict) else {})
        success = body["success"]
        if not isinstance(success, dict):
            raise SiteLayoutError(f"TCG+ {path}: unexpected answer")
        return success


def _server_time(header: str | None) -> tuple[dt.datetime, dt.datetime] | None:
    """An answer's ``Date`` header as TCG+'s time, with the PC's UTC time now; ``None`` without a readable one."""
    received = dt.datetime.now(dt.UTC)
    if not header:
        logger.debug("TCG+ answer without a Date header")
        return None
    try:
        sent = email.utils.parsedate_to_datetime(header)
    except (TypeError, ValueError):
        logger.debug("TCG+ answer with an unreadable Date header %r", header)
        return None
    if sent.tzinfo is None:  # "-0000": UTC by RFC 5322
        sent = sent.replace(tzinfo=dt.UTC)
    return sent, received


def account_id(token: str) -> str:
    """The Bandai Namco ID named in a session token's payload; ``""`` when it names none."""
    try:
        payload = token.split(".")[1]
        data = json.loads(base64.urlsafe_b64decode(payload + "=" * (-len(payload) % 4)))
        return str(data["bnid"]["userID"])
    except (IndexError, ValueError, binascii.Error, KeyError, TypeError):
        logger.warning("TCG+ session token names no account; duplicate sign-ins can't be told apart")
        return ""


def answer_items(answers: Sequence[Answer]) -> list[dict[str, str]]:
    """The answers as the TCG+ site sends them (``questionnaire_items``), sorted by question id."""
    return [
        {"id": str(a.question.id), "answer": ",".join(a.values), "title": a.question.title}
        for a in sorted(answers, key=lambda a: a.question.id)
    ]


def _question(event_id: int, item: Any) -> Question | None:
    """One questionnaire item; ``None`` when the app can't show it (logged). Raises ``SiteLayoutError``."""
    if not isinstance(item, dict) or any(item.get(k) in (None, "") for k in ("id", "type", "title")):
        raise SiteLayoutError(f"TCG+ questionnaire of event {event_id}: a question without id, type or title")
    try:
        question_id = int(item["id"])
    except (TypeError, ValueError) as ex:
        raise SiteLayoutError(f"TCG+ questionnaire of event {event_id}: question id {item['id']!r}") from ex
    kind = INPUT_TYPES.get(whole_number(item["type"]))
    if kind is None:
        logger.warning(
            "TCG+ event %d: question %d has an unknown type %r; entry left to the site",
            event_id,
            question_id,
            item["type"],
        )
        return None
    if item.get("sub_questions"):
        logger.warning(
            "TCG+ event %d: question %d has follow-up questions; entry left to the site", event_id, question_id
        )
        return None
    options = item.get("answer_list") or []
    if not isinstance(options, list) or (kind in (QuestionKind.SINGLE, QuestionKind.MULTIPLE) and not options):
        raise SiteLayoutError(f"TCG+ questionnaire of event {event_id}: question {question_id} has no choices")
    return Question(question_id, kind, str(item["title"]), bool(item.get("required")), tuple(str(o) for o in options))


def _refusal(ex: _Refused) -> EntryResult:
    if TERMS & ex.fields:
        return EntryResult(EntryOutcome.NEEDS_SITE)
    known = refusals.outcome([code for code, _ in ex.codes])
    if known is not None:
        return EntryResult(known)
    return EntryResult(EntryOutcome.REFUSED, ex.reason())


def _code(message: str) -> tuple[str, dict[str, Any]]:
    """A TCG+ message (``"code"`` or ``"code|{json}"``) as its code and the values sent with it."""
    code, _, raw = message.partition("|")
    try:
        values = json.loads(raw) if raw else {}
    except ValueError:
        logger.warning("TCG+ message %r: values unreadable", code)
        values = {}
    return code.strip(), values if isinstance(values, dict) else {}


def _field(body: dict[str, Any], name: str) -> str:
    value = body.get(name)
    if not value:
        raise SiteLayoutError(f"TCG+ answer has no {name}")
    return str(value)


def _find_text(value: Any, name: str) -> str:
    """The first ``name`` value anywhere in a nested answer."""
    if isinstance(value, dict):
        if value.get(name):
            return clean_text(value[name])
        children = value.values()
    elif isinstance(value, list):
        children = value
    else:
        return ""
    return next((found for child in children if (found := _find_text(child, name))), "")


def _event_id(entry: Any) -> int | None:
    """An entry's event ID (``event_id`` when the entry has its own ``id``)."""
    if not isinstance(entry, dict):
        return None
    try:
        return int(entry.get("event_id") or entry["id"])
    except (KeyError, TypeError, ValueError):
        return None
