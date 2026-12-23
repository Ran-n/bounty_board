#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/15 20:49:56.275257
Revised: 2026/12/16 01:03:14.206193

The differential goldens of batch B2 (``model/update``, ``platform/releases``, ``platform/windows``,
``tools/release``), read by ``scripts/rust_goldens.py``.

``icon.json`` is the app icon as ``adapters/windows/icon.py`` draws it: the BLAKE3 hash of the RGBA pixels at every size
of the ``.ico``, of the 96 px drawing and of the tray icon at 32, 24 and 16 px, which the Rust crate reads from
``assets/icons`` and its own ``assets/icon-96.png`` and ``assets/tray-32.png``. ``open_commands.json`` is the program
``adapters/windows/browsers.py``'s ``executable`` reads from a corpus of registry open commands. ``versions.json`` is
``domain/updates.py``'s reading of a corpus of version texts, and its error's message. ``python_str.json`` is Python's
``str()`` of JSON values, as ``application/updates.py`` reads the 0.x helper's ``result.json`` and
``adapters/github_releases.py`` a forge's answer. ``command_lines.json`` is the command line ``subprocess`` writes for
each argument list (``list2cmdline``), as the app started the browser, the update helper and each version.
"""

import json
import subprocess
from collections.abc import Callable
from pathlib import Path
from typing import Any

import blake3

from bounty_board.adapters.windows.browsers import executable
from bounty_board.adapters.windows.icon import draw_icon, draw_tray_icon
from bounty_board.domain import updates

ICO_SIZES = (256, 128, 96, 64, 48, 32, 24, 16)  # every .ico frame and the 96 px drawing beside it
TRAY_SIZES = (32, 24, 16)  # the tray drawing and the .ico frames it shares
COMMANDS = [
    r'"C:\x\firefox.exe" -osint -url "%1"',
    r"C:\x\chrome.exe -- %1",
    r"C:\Program Files\x\Edge.EXE --single-argument %1",
    r'"C:\Program Files\Mozilla Firefox\firefox.exe"',
    r"  C:\x\Brave.exe  ",
    r'  "C:\y z\opera.exe" "%1"',
    "rundll32 url.dll,%1",
    '"',
    '""',
    "",
    ".exe",
    r"C:\a.exe\b.exe -x",
    r'"C:\unclosed.exe',
    "not a program",
    # Non-ASCII folders: the program is cut at the same character as in Python, `İ` followed by more text included
    # (lower() makes that letter two characters, so the cut lands one character late, in both).
    "C:\\\u212ax\\c.exe -- %1",
    "C:\\Users\\Jos\u00e9\\Navegador.EXE %1",
    '"C:\\\u00fcber\\b.exe" %1',
    "C:\\\u0130\\c.exe",
    "C:\\\u0130\\c.exe -- %1",
    "C:\\\u0130\u0130\\b.EXE -x",
    "\u0130\u0130.exe",
    "\u0130.ex",
    "C:\\\u00df\\c.ExE",
    # White space as Python's strip() sees it: the separators U+001C-U+001F and Unicode's spaces.
    "\x1cC:\\x\\a.exe\x1f",
    '\u3000"C:\\y\\b.exe"\x85',
    "\x1d\u2028C:\\z\\c.exe\x1e\u00a0",
]
VERSIONS = [
    "0.17.0",
    "v0.17.0",
    " 1.2.3 ",
    "1.2",
    "1.2.3.4",
    "v1.2.3-rc1",
    "V1.2.3",
    "unknown",
    "",
    "01.2.3",
    "1..3",
    # Python ints have no upper bound: a part past 2**64 still reads, printed in full.
    "99999999999999999999.0.0",
    "1.0.18446744073709551616",
    "007.000.010",
    # The error quotes the text as Python's repr() does: the quote it picks, escapes, characters not printable.
    "it's",
    'say "it\'s"',
    'a"b',
    "a\tb\\c\n\r",
    "\x00\x1f\x7f\x85\xa0\xad",
    "\u200b\u2028\ud7ff\ue000",
    "\U000e0001\U0001f600\u00e9",
]
# JSON values as the 0.x helper's result.json or a forge's answer could hold them. (Objects of one key only, and
# whole numbers within 64 bits: past those, serde_json sorts keys and reads a float, see python_text.rs.)
JSON_VALUES = [
    '"0.17.0"',
    '""',
    "null",
    "true",
    "false",
    "0",
    "-7",
    "18446744073709551615",
    "1.5",
    "1.0",
    "-0.0",
    "1e16",
    "1e22",
    "0.0001",
    "0.00001",
    "123456789.123456789",
    "[]",
    '[1, "a", null, true, 2.5, [false]]',
    '{"version": "it\'s"}',
    '{"a": {"b": ["c\\td", "e\\u0000"]}}',
    '["say \\"it\'s\\"", "\\u00a0\\u200b\\ud83d\\ude00"]',
]
# Argument lists as the app starts programs with them: paths with spaces, quotes, backslashes before a quote or at
# the end, empty arguments, tabs and characters outside ASCII.
ARGV_LISTS = [
    [r"C:\x\firefox.exe", "https://x.test/a?b=1&c=2"],
    [r"C:\Program Files\Mozilla Firefox\firefox.exe", "https://x.test/"],
    ["cmd", "/c", "echo %MARK%> out.txt"],
    ["a", ""],
    [""],
    ['say "hi"'],
    ['a\\"b'],
    ['a\\\\"b c'],
    [r"C:\y z\\"],
    [r"C:\y\\"],
    ["tab\there", "back\\slash"],
    ['"'],
    ["\\"],
    ["\\ \\"],
    ["Jos\u00e9 \U0001f600", "\u3000"],
]


def command_lines_golden() -> list[dict[str, Any]]:
    """Each argument list and the command line Python's ``subprocess`` builds from it."""
    return [{"argv": argv, "line": subprocess.list2cmdline(argv)} for argv in ARGV_LISTS]


def icon_golden() -> dict[str, Any]:
    """Every icon size's pixels, hashed, and the tray icon's."""
    return {
        "icon": {str(size): blake3.blake3(draw_icon(size).tobytes()).hexdigest() for size in ICO_SIZES},
        "tray": {str(size): blake3.blake3(draw_tray_icon(size).tobytes()).hexdigest() for size in TRAY_SIZES},
    }


def open_commands_golden() -> list[dict[str, Any]]:
    """Each open command and the program it runs (``null`` when it names none)."""
    return [{"command": command, "program": _shown(executable(command))} for command in COMMANDS]


def _shown(path: Path | None) -> str | None:
    return None if path is None else str(path)


def versions_golden() -> list[dict[str, Any]]:
    """Each text read as a version, printed, and the error's message (``null`` when there is none)."""
    out = []
    for text in VERSIONS:
        version = updates.version_or_none(text)
        try:
            updates.parse_version(text)
            error = None
        except ValueError as ex:
            error = str(ex)
        out.append({"text": text, "version": None if version is None else str(version), "error": error})
    return out


def python_str_golden() -> list[dict[str, Any]]:
    """Each JSON text and Python's ``str()`` of what ``json.loads`` reads from it."""
    return [{"json": text, "str": str(json.loads(text))} for text in JSON_VALUES]


GOLDENS: dict[Path, Callable[[], Any]] = {
    Path("crates/platform/windows/goldens/icon.json"): icon_golden,
    Path("crates/platform/windows/goldens/open_commands.json"): open_commands_golden,
    Path("crates/platform/windows/goldens/command_lines.json"): command_lines_golden,
    Path("crates/model/update/goldens/versions.json"): versions_golden,
    Path("crates/model/update/goldens/python_str.json"): python_str_golden,
}
