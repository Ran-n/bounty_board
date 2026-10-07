#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/07 10:03:57.882082
Revised: 2026/10/07 14:42:30.698093

Translations shared by every layer: the UI, the alerts the domain writes and
the labels the application builds. A shared kernel, like the standard
library: it imports nothing from the app, so any layer may use it.

Catalogs are JSON files in ``locales/`` (one per language, English is the
source). Nested objects become dotted keys; a leaf object with ``one`` and
``other`` is a plural. A key missing from a language falls back to English;
a key missing from English is logged and shown as the key itself.

The language is process-wide: ``choose("")`` follows the system language
given to ``configure`` (when the app knows it), any other value picks that
language. Unknown languages fall back to English.
"""

import datetime as dt
import json
import logging
import re
from functools import cache
from importlib import resources
from typing import Any

logger = logging.getLogger("bounty_board.i18n")

DEFAULT = "en"
LANGUAGES = {
    "en": "English",
    "es": "Español",
    "gl": "Galego",
    "fr": "Français",
    "de": "Deutsch",
    "it": "Italiano",
    "ja": "日本語",
}
"""Supported languages by code, each named in itself (how a language picker lists them)."""
FLAGS = {"en": "gb", "es": "es", "gl": "es-ga", "fr": "fr", "de": "de", "it": "it", "ja": "jp"}
"""The flag a language picker shows for each language: ISO 3166 country (or subdivision) code."""
SYSTEM = ""
"""The ``Settings.language`` value that follows the system language."""

_TOKEN = re.compile(r"%[aAbBdemnYHM%]")

_system = DEFAULT
_current = DEFAULT


def resolve(tag: str | None) -> str:
    """Supported language for a locale tag ("es_ES", "gl-ES", "ja"); English when it isn't supported."""
    code = (tag or "").replace("-", "_").split("_")[0].split(".")[0].lower()
    return code if code in LANGUAGES else DEFAULT


def configure(system_tag: str | None) -> str:
    """Remember the system's locale tag; returns the language it resolves to."""
    global _system
    _system = resolve(system_tag)
    logger.info("system language: %s (from %r)", _system, system_tag)
    return _system


def system_language() -> str:
    return _system


def choose(setting: str) -> str:
    """Use the language a ``Settings.language`` value names (``SYSTEM`` = the system's); returns it."""
    global _current
    code = _system if setting == SYSTEM else resolve(setting)
    if code != _current:
        logger.info("language: %s", code)
    _current = code
    return code


def language() -> str:
    """The language in use."""
    return _current


def t(key: str, **values: Any) -> str:
    """The text for ``key`` in the language in use, with ``{name}`` placeholders filled from ``values``."""
    return _fill(key, _lookup(key), values)


def tn(key: str, count: int, **values: Any) -> str:
    """Plural text: the ``one`` or ``other`` form of ``key`` for ``count``, which fills ``{count}``."""
    form = _plural_form(_current, count)
    text = _catalog(_current).get(f"{key}.{form}") or _catalog(DEFAULT).get(f"{key}.{form}")
    if text is None:
        text = _lookup(f"{key}.other")
    return _fill(key, text, {"count": count, **values})


def label(group: str, name: str) -> str:
    """Translated name of a known value (a region, a field) under ``group``; ``name`` itself when unknown."""
    key = f"{group}.{name}"
    return t(key) if key in _catalog(DEFAULT) else name


def format_date(moment: dt.date, style: str) -> str:
    """``moment`` in the language's pattern for ``style`` (``date.<style>`` in the catalog).

    Patterns use %a/%A (weekday short/long), %b/%B (month short/long), %d/%e
    (day with/without zero), %m/%n (month number with/without zero), %Y, %H, %M.
    """
    pattern = t(f"date.{style}")

    def token(match: re.Match[str]) -> str:
        code = match.group()[1]
        if code == "%":
            return "%"
        if code in "aA":
            return t(f"date.{'weekdays' if code == 'A' else 'weekdays_short'}").split(",")[moment.weekday()]
        if code in "bB":
            return t(f"date.{'months' if code == 'B' else 'months_short'}").split(",")[moment.month - 1]
        if code in "HM" and not isinstance(moment, dt.datetime):
            raise ValueError(f"date style {style!r} needs a time of day")
        return {
            "d": f"{moment.day:02d}",
            "e": str(moment.day),
            "m": f"{moment.month:02d}",
            "n": str(moment.month),
            "Y": str(moment.year),
            "H": f"{getattr(moment, 'hour', 0):02d}",
            "M": f"{getattr(moment, 'minute', 0):02d}",
        }[code]

    return _TOKEN.sub(token, pattern)


def decimal(value: float, digits: int) -> str:
    """``value`` with ``digits`` decimals and the language's decimal separator."""
    return f"{value:.{digits}f}".replace(".", t("number.decimal_separator"))


def keys(code: str) -> dict[str, str]:
    """Every flattened key of one language's catalog with its text (for checks and tests)."""
    return dict(_catalog(code))


# ------------------------------------------------------------------ internals


def _lookup(key: str) -> str:
    text = _catalog(_current).get(key)
    if text is None:
        text = _catalog(DEFAULT).get(key)
        if text is None:
            logger.error("missing translation key %r", key)
            return key
    return text


def _fill(key: str, text: str, values: dict[str, Any]) -> str:
    if not values:
        return text
    try:
        return text.format(**values)
    except (KeyError, IndexError, ValueError) as ex:
        logger.error("translation %r (%s) can't be filled from %s: %s", key, _current, sorted(values), ex)
        return text


def _plural_form(code: str, count: int) -> str:
    if code == "ja":
        return "other"
    if code == "fr":
        return "one" if count in (0, 1) else "other"
    return "one" if count == 1 else "other"


@cache
def _catalog(code: str) -> dict[str, str]:
    path = resources.files("bounty_board.i18n") / "locales" / f"{code}.json"
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        logger.error("no translation catalog for %r", code)
        return {}
    except ValueError as ex:
        logger.error("translation catalog %r is not valid JSON: %s", code, ex)
        return {}
    return _flatten(data)


def _flatten(data: dict[str, Any], prefix: str = "") -> dict[str, str]:
    out: dict[str, str] = {}
    for name, value in data.items():
        key = f"{prefix}{name}"
        if isinstance(value, dict):
            out.update(_flatten(value, key + "."))
        else:
            out[key] = str(value)
    return out
