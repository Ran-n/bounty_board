#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/08 13:25:33.386297
Revised: 2026/10/10 00:19:37.679668

``TcgPlusAccountApi`` for Bandai TCG+: the calls its own website makes for a
signed-in player, read from that site's code. The user signs in on the TCG+
site itself (Bandai Namco ID only sends players back to its own registered
pages), then hands the app the session token; these are the calls that token
then drives:

- ``GET  /api/user/profile`` → who the token belongs to (``player_name``);
- ``GET  /api/user/register/refresh_token`` → a fresh ``user_token``;
- ``GET  /api/user/event/{id}`` and ``.../before_application_questionnaire`` → entry conditions;
- ``POST /api/user/event/apply/{id}`` → entered (``team_status`` "alternate winning" = waiting list),
  or ``not_registered_address``;
- ``DELETE /api/user/{id}/register`` → entry withdrawn;
- ``GET  /api/user/my/event?selected_tab=1`` → the events entered.

The token travels in the ``X-Authentication`` header. It is a JWT whose
payload names the Bandai Namco ID (``bnid.userID``), read without checking
the signature only to tell accounts apart. A refusal comes as
``{"error": {"code": 400, "validations": {...}}}``, each validation being
``"messageKey|{json}"``; the keys are turned into words for the user.
Tokens are never logged.
"""

import base64
import binascii
import json
import logging
import re
from typing import Any

import httpx

from bounty_board.adapters.http_errors import one_line
from bounty_board.adapters.official_site.client import USER_AGENT
from bounty_board.adapters.tcg_plus.parser import clean_text, moment
from bounty_board.adapters.tcg_plus.source import ONE_PIECE_EN
from bounty_board.application.ports.site import SiteLayoutError, SourceError
from bounty_board.application.ports.store_entries import SignedOutError
from bounty_board.domain.store_entries import EntryConditions, EntryOutcome, EntryResult, TcgPlusAccount

logger = logging.getLogger("bounty_board.adapters.tcg_plus.account")

API_URL = "https://api.bandai-tcg-plus.com/api"
AUTH_HEADER = "X-Authentication"
CANCEL_REASON = 4
"""What the TCG+ site sends when a player cancels their own entry."""
WAITING_LIST = "alternate winning"
ENTRIES_PAGE = 100
MAX_ENTRY_PAGES = 5
TERMS = {"term_of_use", "privacy_policy"}


class _Refused(SourceError):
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
    def messages(self) -> list[str]:
        """TCG+'s message keys: its alert, each validation's (``"key|{json}"``), and exception messages."""
        found = [str(self.error["alert"])] if self.error.get("alert") else []
        raw = self.error.get("validations")
        for messages in raw.values() if isinstance(raw, dict) else ():
            found += [str(m).split("|", 1)[0] for m in (messages if isinstance(messages, list) else [messages])]
        found += [
            str(e["message"]) for e in self.error.get("exception") or [] if isinstance(e, dict) and e.get("message")
        ]
        return found

    def reason(self) -> str:
        """The refusal in words: TCG+'s message keys, else the faulty fields, its message or the status."""
        keys = self.messages or sorted(self.fields)
        if keys:
            return "; ".join(dict.fromkeys(_words(k) for k in keys))
        return str(self.error.get("message") or f"HTTP {self.status}")


class TcgPlusAccounts:
    def __init__(self, http: httpx.Client) -> None:
        self._http = http
        self._app_version = ""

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
            team=_int(event.get("team_count")) > 1,
            identity_check=any(
                bool(event.get(k)) for k in ("is_mynumber_auth_entry", "event_application_face_recognition_setting")
            ),
            questionnaire=self._has_questionnaire(token, event_id),
            appliable=bool(event.get("is_appliable_by_user", True)),
            opens_at=opens_at,
        )

    def register(self, token: str, event_id: int) -> EntryResult:
        payload = {"questionnaire_items": [], "pref_code_for_add_points": None, "app_version": self._version()}
        try:
            body = self._request("POST", f"/user/event/apply/{event_id}", token=token, json=payload)
        except _Refused as ex:
            return _refusal(ex)
        if body.get("not_registered_address") is True:
            return EntryResult(EntryOutcome.NEEDS_ADDRESS)
        waiting = body.get("team_status") == WAITING_LIST
        return EntryResult(EntryOutcome.WAITLISTED if waiting else EntryOutcome.REGISTERED)

    def cancel(self, token: str, event_id: int) -> EntryResult:
        try:
            self._request("DELETE", f"/user/{event_id}/register", token=token, json={"cancel_reason": CANCEL_REASON})
        except _Refused as ex:
            return _refusal(ex)
        return EntryResult(EntryOutcome.CANCELLED)

    def entered(self, token: str) -> set[int]:
        found: set[int] = set()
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
            found |= {i for i in (_event_id(e) for e in events) if i is not None}
            if not events or (number + 1) * ENTRIES_PAGE >= _int(body.get("total")):
                return found
        logger.warning("TCG+: more than %d entries; read the first %d", MAX_ENTRY_PAGES * ENTRIES_PAGE, len(found))
        return found

    # ------------------------------------------------------------- internals

    def _has_questionnaire(self, token: str, event_id: int) -> bool:
        try:
            body = self._request("GET", f"/user/event/{event_id}/before_application_questionnaire", token=token)
        except _Refused as ex:
            if ex.status == 404:
                logger.debug("TCG+ event %d has no questionnaire", event_id)
                return False
            raise SourceError(f"TCG+ questionnaire of event {event_id}: {ex.reason()}") from ex
        items = body.get("items")
        return isinstance(items, list) and len(items) > 0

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

        Raises ``SignedOutError`` (401), ``_Refused`` (other error answers), ``SourceError`` (network) or
        ``SiteLayoutError`` (not the expected JSON).
        """
        headers = {"User-Agent": USER_AGENT}
        if token is not None:
            headers[AUTH_HEADER] = token
        try:
            response = self._http.request(method, API_URL + path, headers=headers, timeout=30, **kwargs)
        except httpx.HTTPError as ex:
            logger.warning("TCG+ %s %s failed: %s", method, path, one_line(ex))
            raise SourceError(f"TCG+: {one_line(ex)}") from ex
        if response.status_code == 401:
            raise SignedOutError("TCG+ no longer accepts the session")
        try:
            body = response.json()
        except ValueError as ex:
            raise SiteLayoutError(f"TCG+ {path}: HTTP {response.status_code}, not JSON") from ex
        if not response.is_success or "success" not in body:
            error = body.get("error") if isinstance(body, dict) else None
            logger.info("TCG+ %s %s refused: HTTP %d", method, path, response.status_code)
            raise _Refused(response.status_code, error if isinstance(error, dict) else {})
        success = body["success"]
        if not isinstance(success, dict):
            raise SiteLayoutError(f"TCG+ {path}: unexpected answer")
        return success


def account_id(token: str) -> str:
    """The Bandai Namco ID named in a session token's payload; ``""`` when it names none."""
    try:
        payload = token.split(".")[1]
        data = json.loads(base64.urlsafe_b64decode(payload + "=" * (-len(payload) % 4)))
        return str(data["bnid"]["userID"])
    except (IndexError, ValueError, binascii.Error, KeyError, TypeError):
        logger.warning("TCG+ session token names no account; duplicate sign-ins can't be told apart")
        return ""


def _refusal(ex: _Refused) -> EntryResult:
    if TERMS & ex.fields:
        return EntryResult(EntryOutcome.NEEDS_SITE)
    return EntryResult(EntryOutcome.REFUSED, ex.reason())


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


def _words(key: str) -> str:
    """``alreadyApplied`` / ``already_applied`` → "already applied"."""
    return re.sub(r"(?<=[a-z])(?=[A-Z])", " ", key).replace("_", " ").lower()


def _int(value: Any) -> int:
    try:
        return int(value)
    except (TypeError, ValueError):
        return 0
