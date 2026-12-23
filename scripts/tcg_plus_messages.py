#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/28 09:29:56.712648
Revised: 2026/12/23 15:00:31.796491

Refresh TCG+'s refusal texts (``crates/platform/tcg-plus/messages``)
from the script its website ships: the ``AlertMessage`` catalog of each
language, in the order the site lists them (``SITE_LANGUAGES``). Only the
app's languages TCG+ has are kept.

Run from the repo root (uv reads the script's dependencies from the block
below; no project environment), through Tor or a proxy named in
``ALL_PROXY`` (without one it asks nothing and stops):
``ALL_PROXY=socks5h://127.0.0.1:9050 uv run scripts/tcg_plus_messages.py``
"""

# /// script
# requires-python = ">=3.12"
# dependencies = ["httpx[socks]>=0.28,<0.29"]
# ///

import json
import logging
import os
import re
import sys
from pathlib import Path

import httpx

logger = logging.getLogger("tcg_plus_messages")

SITE = "https://www.bandai-tcg-plus.com/"
SITE_LANGUAGES = ("ja", "en", "fr", "zh_tw", "th", "es", "pt")
"""The site's ``AlertMessage`` catalogs, in the order its script holds them."""
KEPT = ("en", "fr", "ja")
"""The app's languages TCG+ has a usable catalog in: its Spanish one is half English with Spanish words swapped in
("The capacity must ser %s or less"), so Spanish reads its English."""
OUT = Path(__file__).resolve().parents[1] / "crates" / "platform" / "tcg-plus" / "messages"
_PAIR = re.compile(r'(\w+):"((?:[^"\\]|\\.)*)"')
_STRING = re.compile(r'"(?:[^"\\]|\\.)*"')


def main() -> int:
    logging.basicConfig(level=logging.INFO, format="%(levelname)s %(message)s")
    if not (os.environ.get("ALL_PROXY") or os.environ.get("HTTPS_PROXY")):
        logger.error("set ALL_PROXY to Tor or a proxy first: this reads a third party's site")
        return 1
    return refresh(OUT)


def refresh(out: Path) -> int:
    """Write the catalogs read from the live site into ``out``; 0 when done, 1 when the site changed shape."""
    try:
        with httpx.Client(follow_redirects=True, timeout=60, headers={"User-Agent": "Mozilla/5.0"}) as http:
            page = http.get(SITE).raise_for_status().text
            found = re.search(r'src="(/dist/js/bundle\.js[^"]*)"', page)
            if found is None:
                logger.error("no bundle.js on %s; the site changed", SITE)
                return 1
            script = http.get(SITE.rstrip("/") + found.group(1)).raise_for_status().text
    except httpx.HTTPError as ex:
        logger.error("could not read %s: %s: %s", SITE, type(ex).__name__, ex)
        return 1
    catalogs = [c for c in (_catalog(script, m.end()) for m in re.finditer(r"AlertMessage:\{", script)) if c]
    if len(catalogs) != len(SITE_LANGUAGES):
        logger.error("found %d message catalogs, expected %d; check SITE_LANGUAGES", len(catalogs), len(SITE_LANGUAGES))
        return 1
    for code, catalog in zip(SITE_LANGUAGES, catalogs, strict=True):
        if code in KEPT:
            path = out / f"{code}.json"
            path.write_text(json.dumps(catalog, ensure_ascii=False, indent=1) + "\n", encoding="utf-8", newline="\n")
            logger.info("%s: %d messages", path.name, len(catalog))
    return 0


def _catalog(script: str, start: int) -> dict[str, str]:
    """The flat ``code: "text"`` object starting at ``start``; empty when it holds anything else."""
    depth, i = 1, start
    while depth:
        string = _STRING.match(script, i) if script[i : i + 1] == '"' else None
        if i >= len(script) or (string is None and script[i] == '"'):
            logger.error("a message catalog never closes; the site's script changed")
            return {}
        if string is not None:
            i = string.end()
            continue
        depth += {"{": 1, "}": -1}.get(script[i], 0)
        i += 1
    body = script[start : i - 1]
    if "{" in _STRING.sub("", body):
        return {}
    try:
        texts = {code: json.loads(f'"{raw}"'.replace("\\'", "'")).strip() for code, raw in _PAIR.findall(body)}
    except ValueError as ex:
        logger.error("a message catalog holds a text JSON can't read (%s); the site's script changed", ex)
        return {}
    return {code: text for code, text in sorted(texts.items()) if text}


if __name__ == "__main__":
    sys.exit(main())
