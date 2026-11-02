#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 10:18:45.783812
Revised: 2026/11/02 08:40:57.273576

HTML to plain text, shared by every adapter that reads web pages.
"""

import html
import re

_INVISIBLE = dict.fromkeys(map(ord, "​‌‍﻿"), None)
HIDDEN_MARKUP = re.compile(r"<(script|style|noscript|template)\b.*?</\1\s*>|<!--.*?-->", re.S | re.I)


def text_of(fragment: str) -> str:
    """HTML fragment to plain text: one line per ``<br>``/block, whitespace collapsed."""
    t = re.sub(r"<br\s*/?>|</(?:p|dd|dt|li|div)>", "\n", fragment, flags=re.I)
    t = re.sub(r"<[^>]+>", " ", t)
    t = html.unescape(t).translate(_INVISIBLE)
    lines = (re.sub(r"[ \t\xa0]+", " ", line).strip() for line in t.splitlines())
    return "\n".join(line for line in lines if line)


def visible_text(page: str) -> str:
    """Text a visitor would read: like ``text_of`` but without scripts, styles, templates and comments."""
    return text_of(HIDDEN_MARKUP.sub(" ", page))
